import { useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { Box, Grid3x3, RotateCcw, RefreshCw, Search, Trash2 } from "lucide-react";
import type { AppLanguage, LbMeshData, LbMeshMeta } from "../../types";

interface MeshViewer3DProps {
  language: AppLanguage;
  meshes: LbMeshMeta[];
  selectedMeshId: string | null;
  meshData: LbMeshData | null;
  deletedMeshIds: Set<string>;
  loading: boolean;
  onSelectMesh: (pathId: string) => void;
  onDeleteMeshes: (pathIds: string[]) => void;
  onRevertDeletedMeshes: (pathIds: string[]) => void;
}

const VERT_SRC = `#version 300 es
precision highp float;
layout(location = 0) in vec3 aPosition;
layout(location = 1) in vec3 aNormal;
uniform mat4 uMvp;
uniform mat4 uModel;
out vec3 vNormal;
out vec3 vWorldPos;
void main() {
  vNormal = mat3(uModel) * aNormal;
  vec4 wp = uModel * vec4(aPosition, 1.0);
  vWorldPos = wp.xyz;
  gl_Position = uMvp * vec4(aPosition, 1.0);
}`;

const FRAG_SRC = `#version 300 es
precision highp float;
in vec3 vNormal;
in vec3 vWorldPos;
uniform vec3 uCamPos;
uniform vec3 uBaseColor;
uniform float uWireframe;
out vec4 fragColor;
void main() {
  if (uWireframe > 0.5) {
    fragColor = vec4(0.94, 0.72, 0.04, 0.9);
    return;
  }
  vec3 n = normalize(vNormal);
  vec3 viewDir = normalize(uCamPos - vWorldPos);
  vec3 light1 = normalize(vec3(0.6, 1.0, 0.8));
  vec3 light2 = normalize(vec3(-0.7, -0.3, -0.5));
  float diff1 = max(dot(n, light1), 0.0);
  float diff2 = max(dot(n, light2), 0.0) * 0.35;
  float rim = pow(1.0 - max(dot(abs(n), viewDir), 0.0), 2.5) * 0.25;
  vec3 col = uBaseColor * (0.28 + diff1 * 0.65 + diff2) + vec3(0.94, 0.72, 0.04) * rim;
  fragColor = vec4(col, 1.0);
}`;

function compileShader(gl: WebGL2RenderingContext, type: number, src: string): WebGLShader {
  const sh = gl.createShader(type)!;
  gl.shaderSource(sh, src);
  gl.compileShader(sh);
  if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
    const info = gl.getShaderInfoLog(sh);
    gl.deleteShader(sh);
    throw new Error(`Shader compile error: ${info}`);
  }
  return sh;
}

function mulMat4(a: Float32Array, b: Float32Array): Float32Array {
  const out = new Float32Array(16);
  for (let c = 0; c < 4; c++) {
    for (let r = 0; r < 4; r++) {
      out[c * 4 + r] =
        a[0 * 4 + r] * b[c * 4 + 0] +
        a[1 * 4 + r] * b[c * 4 + 1] +
        a[2 * 4 + r] * b[c * 4 + 2] +
        a[3 * 4 + r] * b[c * 4 + 3];
    }
  }
  return out;
}

function perspectiveMat4(fovRad: number, aspect: number, near: number, far: number): Float32Array {
  const f = 1.0 / Math.tan(fovRad / 2);
  const nf = 1 / (near - far);
  return new Float32Array([
    f / aspect, 0, 0, 0,
    0, f, 0, 0,
    0, 0, (far + near) * nf, -1,
    0, 0, 2 * far * near * nf, 0,
  ]);
}

function lookAtMat4(eye: [number, number, number], target: [number, number, number]): Float32Array {
  let zx = eye[0] - target[0];
  let zy = eye[1] - target[1];
  let zz = eye[2] - target[2];
  const zLen = Math.hypot(zx, zy, zz) || 1;
  zx /= zLen; zy /= zLen; zz /= zLen;

  let xx = 1 * zz - 0 * zy;
  let xy = 0 * zx - 0 * zz;
  let xz = 0 * zy - 1 * zx;
  // up = [0, 1, 0]
  xx = zz; xy = 0; xz = -zx;
  const xLen = Math.hypot(xx, xy, xz) || 1;
  xx /= xLen; xy /= xLen; xz /= xLen;

  const yx = zy * xz - zz * xy;
  const yy = zz * xx - zx * xz;
  const yz = zx * xy - zy * xx;

  return new Float32Array([
    xx, yx, zx, 0,
    xy, yy, zy, 0,
    xz, yz, zz, 0,
    -(xx * eye[0] + xy * eye[1] + xz * eye[2]),
    -(yx * eye[0] + yy * eye[1] + yz * eye[2]),
    -(zx * eye[0] + zy * eye[1] + zz * eye[2]),
    1,
  ]);
}

export function MeshViewer3D({
  language,
  meshes,
  selectedMeshId,
  meshData,
  deletedMeshIds,
  loading,
  onSelectMesh,
  onDeleteMeshes,
  onRevertDeletedMeshes,
}: MeshViewer3DProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const listParentRef = useRef<HTMLDivElement | null>(null);
  const [wireframe, setWireframe] = useState<"solid" | "wire" | "both">("both");
  const [autoRotate, setAutoRotate] = useState(false);
  const [query, setQuery] = useState("");
  const [checkedIds, setCheckedIds] = useState<Set<string>>(() => new Set());

  const filteredMeshes = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return meshes;
    return meshes.filter((m) => m.name.toLowerCase().includes(q) || m.pathId.includes(q));
  }, [meshes, query]);

  const checkedList = useMemo(() => Array.from(checkedIds), [checkedIds]);
  const checkedDeletedList = useMemo(
    () => checkedList.filter((id) => deletedMeshIds.has(id)),
    [checkedList, deletedMeshIds]
  );

  useEffect(() => {
    setCheckedIds(new Set());
    setQuery("");
  }, [meshes]);

  const rowVirtualizer = useVirtualizer({
    count: filteredMeshes.length,
    getScrollElement: () => listParentRef.current,
    estimateSize: () => 48,
    overscan: 10,
  });

  const camRef = useRef({
    yaw: 0.65,
    pitch: 0.4,
    dist: 3.0,
    panX: 0,
    panY: 0,
    center: [0, 0, 0] as [number, number, number],
    radius: 1.0,
  });

  const dragRef = useRef<{
    active: boolean;
    mode: "orbit" | "pan";
    lastX: number;
    lastY: number;
  }>({ active: false, mode: "orbit", lastX: 0, lastY: 0 });

  const resetCamera = () => {
    const c = camRef.current;
    c.yaw = 0.65;
    c.pitch = 0.4;
    c.dist = Math.max(c.radius * 2.6, 0.25);
    c.panX = 0;
    c.panY = 0;
  };

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !meshData || meshData.vertices.length === 0 || meshData.indices.length === 0) {
      return;
    }

    const gl = canvas.getContext("webgl2", { antialias: true });
    if (!gl) return;

    // Compute bounding box to auto-center & auto-fit camera
    const verts = meshData.vertices;
    let minX = Infinity, minY = Infinity, minZ = Infinity;
    let maxX = -Infinity, maxY = -Infinity, maxZ = -Infinity;
    for (let i = 0; i < verts.length; i += 3) {
      const x = verts[i], y = verts[i + 1], z = verts[i + 2];
      if (x < minX) minX = x; if (x > maxX) maxX = x;
      if (y < minY) minY = y; if (y > maxY) maxY = y;
      if (z < minZ) minZ = z; if (z > maxZ) maxZ = z;
    }
    const cx = (minX + maxX) * 0.5;
    const cy = (minY + maxY) * 0.5;
    const cz = (minZ + maxZ) * 0.5;
    const radius = Math.max(Math.hypot(maxX - minX, maxY - minY, maxZ - minZ) * 0.5, 0.05);
    camRef.current.center = [cx, cy, cz];
    camRef.current.radius = radius;
    camRef.current.dist = radius * 2.6;
    camRef.current.panX = 0;
    camRef.current.panY = 0;

    const vs = compileShader(gl, gl.VERTEX_SHADER, VERT_SRC);
    const fs = compileShader(gl, gl.FRAGMENT_SHADER, FRAG_SRC);
    const prog = gl.createProgram()!;
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    gl.deleteShader(vs);
    gl.deleteShader(fs);

    const vao = gl.createVertexArray()!;
    gl.bindVertexArray(vao);

    const vbo = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(meshData.vertices), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);

    const nbo = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, nbo);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(meshData.normals), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 0, 0);

    const ibo = gl.createBuffer()!;
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint32Array(meshData.indices), gl.STATIC_DRAW);

    // Wireframe edge indices (3 edges per triangle)
    const wireIndices = new Uint32Array(meshData.indices.length * 2);
    for (let i = 0, w = 0; i < meshData.indices.length; i += 3) {
      const a = meshData.indices[i];
      const b = meshData.indices[i + 1];
      const c = meshData.indices[i + 2];
      wireIndices[w++] = a; wireIndices[w++] = b;
      wireIndices[w++] = b; wireIndices[w++] = c;
      wireIndices[w++] = c; wireIndices[w++] = a;
    }
    const wbo = gl.createBuffer()!;
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, wbo);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, wireIndices, gl.STATIC_DRAW);

    const uMvp = gl.getUniformLocation(prog, "uMvp");
    const uModel = gl.getUniformLocation(prog, "uModel");
    const uCamPos = gl.getUniformLocation(prog, "uCamPos");
    const uBaseColor = gl.getUniformLocation(prog, "uBaseColor");
    const uWireframe = gl.getUniformLocation(prog, "uWireframe");
    const ident = new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);

    let rafId = 0;
    const render = () => {
      const dpr = window.devicePixelRatio || 1;
      const w = Math.max(1, Math.floor(canvas.clientWidth * dpr));
      const h = Math.max(1, Math.floor(canvas.clientHeight * dpr));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }

      const cam = camRef.current;
      if (autoRotate && !dragRef.current.active) {
        cam.yaw += 0.008;
      }

      const cosP = Math.cos(cam.pitch);
      const tx = cam.center[0] + cam.panX;
      const ty = cam.center[1] + cam.panY;
      const tz = cam.center[2];
      const ex = tx + cam.dist * cosP * Math.sin(cam.yaw);
      const ey = ty + cam.dist * Math.sin(cam.pitch);
      const ez = tz + cam.dist * cosP * Math.cos(cam.yaw);

      const proj = perspectiveMat4((45 * Math.PI) / 180, w / h, cam.radius * 0.01, cam.radius * 100);
      const view = lookAtMat4([ex, ey, ez], [tx, ty, tz]);
      const mvp = mulMat4(proj, view);

      gl.viewport(0, 0, w, h);
      gl.clearColor(0.055, 0.067, 0.086, 1.0);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.enable(gl.DEPTH_TEST);

      gl.useProgram(prog);
      gl.bindVertexArray(vao);
      gl.uniformMatrix4fv(uMvp, false, mvp);
      gl.uniformMatrix4fv(uModel, false, ident);
      gl.uniform3f(uCamPos, ex, ey, ez);
      gl.uniform3f(uBaseColor, 0.62, 0.72, 0.84);

      if (wireframe === "solid" || wireframe === "both") {
        gl.enable(gl.POLYGON_OFFSET_FILL);
        gl.polygonOffset(1, 1);
        gl.uniform1f(uWireframe, 0.0);
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);
        gl.drawElements(gl.TRIANGLES, meshData.indices.length, gl.UNSIGNED_INT, 0);
        gl.disable(gl.POLYGON_OFFSET_FILL);
      }

      if (wireframe === "wire" || wireframe === "both") {
        gl.uniform1f(uWireframe, 1.0);
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, wbo);
        gl.drawElements(gl.LINES, wireIndices.length, gl.UNSIGNED_INT, 0);
      }

      rafId = requestAnimationFrame(render);
    };

    rafId = requestAnimationFrame(render);
    return () => {
      cancelAnimationFrame(rafId);
      gl.deleteBuffer(vbo);
      gl.deleteBuffer(nbo);
      gl.deleteBuffer(ibo);
      gl.deleteBuffer(wbo);
      gl.deleteVertexArray(vao);
      gl.deleteProgram(prog);
    };
  }, [meshData, wireframe, autoRotate]);

  const selectedMeta = meshes.find((m) => m.pathId === selectedMeshId) ?? null;

  return (
    <div className="flex flex-col h-full w-full bg-binance-canvas">
      {/* Toolbar */}
      <div className="flex items-center justify-between gap-3 px-4 py-2 bg-binance-card border-b border-binance-hairline flex-wrap shrink-0">
        <div className="flex items-center gap-2.5 flex-wrap">
          <Box className="w-4 h-4 text-binance-yellow" />
          <select
            value={selectedMeshId ?? ""}
            onChange={(e) => onSelectMesh(e.target.value)}
            disabled={meshes.length === 0}
            className="bg-binance-elevated border border-binance-hairline rounded px-2.5 py-1 text-xs font-mono text-binance-body max-w-xs"
          >
            {meshes.length === 0 ? (
              <option value="">{language === "vi" ? "Không có Mesh" : "No Mesh assets"}</option>
            ) : (
              meshes.map((m) => (
                <option key={m.pathId} value={m.pathId}>
                  {m.name || m.pathId} ({m.triangleCount.toLocaleString()} tris)
                </option>
              ))
            )}
          </select>
          {selectedMeta && (
            <span className="text-[11px] font-mono text-binance-muted">
              {selectedMeta.vertexCount.toLocaleString()} verts · {selectedMeta.triangleCount.toLocaleString()} tris · {selectedMeta.subMeshCount} submesh
            </span>
          )}
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() =>
              setWireframe((w) => (w === "both" ? "solid" : w === "solid" ? "wire" : "both"))
            }
            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded bg-binance-elevated hover:bg-binance-hairline border border-binance-hairline text-xs text-binance-body transition"
          >
            <Grid3x3 className="w-3.5 h-3.5 text-binance-yellow" />
            <span>
              {wireframe === "both"
                ? "Shaded + Wire"
                : wireframe === "solid"
                  ? "Shaded"
                  : "Wireframe"}
            </span>
          </button>

          <button
            type="button"
            onClick={() => setAutoRotate((r) => !r)}
            className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded border text-xs transition ${
              autoRotate
                ? "bg-binance-yellow/15 border-binance-yellow/40 text-binance-yellow"
                : "bg-binance-elevated border-binance-hairline text-binance-body hover:bg-binance-hairline"
            }`}
          >
            <RefreshCw className="w-3.5 h-3.5" />
            <span>{language === "vi" ? "Tự xoay" : "Auto-Rotate"}</span>
          </button>

          <button
            type="button"
            onClick={resetCamera}
            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded bg-binance-elevated hover:bg-binance-hairline border border-binance-hairline text-xs text-binance-body transition"
          >
            <RotateCcw className="w-3.5 h-3.5" />
            <span>{language === "vi" ? "Đặt lại góc" : "Reset View"}</span>
          </button>
        </div>
      </div>

      {/* Main split: Mesh list + 3D Viewport */}
      <div className="flex flex-1 min-h-0 overflow-hidden">
        {meshes.length > 0 && (
          <aside className="w-72 shrink-0 border-r border-binance-hairline bg-binance-card flex flex-col min-h-0">
            <div className="p-2.5 border-b border-binance-hairline flex flex-col gap-2">
              <div className="relative">
                <Search className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-binance-muted pointer-events-none" />
                <input
                  type="search"
                  placeholder={language === "vi" ? `Tìm Mesh (${meshes.length})...` : `Filter meshes (${meshes.length})...`}
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  className="w-full pl-8 pr-2.5 py-1.5 rounded-md bg-binance-canvas border border-binance-hairline text-xs text-binance-body placeholder:text-binance-muted focus:outline-none focus:border-binance-yellow"
                />
              </div>
              <div className="flex items-center justify-between gap-2 text-[11px]">
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => setCheckedIds(new Set(filteredMeshes.map((m) => m.pathId)))}
                    className="text-binance-yellow hover:underline font-medium"
                  >
                    {language === "vi" ? "Chọn tất cả" : "Select all"}
                  </button>
                  {checkedIds.size > 0 && (
                    <>
                      <span className="text-binance-hairline">|</span>
                      <button
                        type="button"
                        onClick={() => setCheckedIds(new Set())}
                        className="text-binance-muted hover:text-binance-body hover:underline"
                      >
                        {language === "vi" ? `Bỏ (${checkedIds.size})` : `Clear (${checkedIds.size})`}
                      </button>
                    </>
                  )}
                </div>
                {deletedMeshIds.size > 0 && (
                  <span className="font-mono text-binance-red">
                    {deletedMeshIds.size} {language === "vi" ? "đã xóa" : "deleted"}
                  </span>
                )}
              </div>
              {(checkedList.length > 0 || (selectedMeshId && deletedMeshIds.has(selectedMeshId))) && (
                <div className="flex items-center gap-1.5 flex-wrap">
                  {checkedList.length > 0 && (
                    <button
                      type="button"
                      onClick={() => onDeleteMeshes(checkedList)}
                      className="inline-flex items-center gap-1 px-2 py-1 rounded bg-binance-red/15 hover:bg-binance-red/25 border border-binance-red/40 text-binance-red text-[11px] font-medium transition"
                    >
                      <Trash2 className="w-3 h-3" />
                      <span>
                        {language === "vi" ? `Xóa (${checkedList.length})` : `Delete (${checkedList.length})`}
                      </span>
                    </button>
                  )}
                  {checkedDeletedList.length > 0 && (
                    <button
                      type="button"
                      onClick={() => onRevertDeletedMeshes(checkedDeletedList)}
                      className="inline-flex items-center gap-1 px-2 py-1 rounded bg-binance-elevated hover:bg-binance-hairline border border-binance-hairline text-binance-body text-[11px] font-medium transition"
                    >
                      <RotateCcw className="w-3 h-3" />
                      <span>{language === "vi" ? `Hoàn tác (${checkedDeletedList.length})` : `Revert (${checkedDeletedList.length})`}</span>
                    </button>
                  )}
                </div>
              )}
            </div>

            <div ref={listParentRef} className="flex-1 overflow-y-auto p-1.5">
              <div
                style={{
                  height: `${rowVirtualizer.getTotalSize()}px`,
                  width: "100%",
                  position: "relative",
                }}
              >
                {rowVirtualizer.getVirtualItems().map((vRow) => {
                  const m = filteredMeshes[vRow.index];
                  const isSelected = m.pathId === selectedMeshId;
                  const isChecked = checkedIds.has(m.pathId);
                  const isDeleted = deletedMeshIds.has(m.pathId);
                  return (
                    <div
                      key={m.pathId}
                      role="button"
                      tabIndex={0}
                      onClick={() => onSelectMesh(m.pathId)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          onSelectMesh(m.pathId);
                        }
                      }}
                      style={{
                        position: "absolute",
                        top: 0,
                        left: 0,
                        width: "100%",
                        height: `${vRow.size - 4}px`,
                        transform: `translateY(${vRow.start}px)`,
                      }}
                      className={`flex items-center gap-2 px-2 py-1 rounded border text-left transition cursor-pointer ${
                        isSelected
                          ? "border-binance-yellow bg-binance-yellow/15"
                          : isDeleted
                            ? "border-binance-red/50 bg-binance-red/10"
                            : "border-transparent hover:bg-binance-elevated"
                      }`}
                    >
                      <input
                        type="checkbox"
                        aria-label={`Select mesh ${m.name}`}
                        checked={isChecked}
                        onClick={(e) => e.stopPropagation()}
                        onChange={() => {
                          setCheckedIds((prev) => {
                            const next = new Set(prev);
                            if (next.has(m.pathId)) next.delete(m.pathId);
                            else next.add(m.pathId);
                            return next;
                          });
                        }}
                        className="accent-binance-yellowSolid rounded shrink-0 cursor-pointer"
                      />
                      <div className="min-w-0 flex-1">
                        <div
                          title={m.name}
                          className={`text-xs truncate ${
                            isDeleted ? "line-through text-binance-red" : "text-binance-body font-medium"
                          }`}
                        >
                          {m.name || m.pathId}
                        </div>
                        <div className="text-[10px] font-mono text-binance-muted">
                          {m.vertexCount.toLocaleString()}v · {m.triangleCount.toLocaleString()}t
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          </aside>
        )}

        {/* Viewport */}
        <div className="relative flex-1 min-h-0">
        {loading && (
          <div className="absolute inset-0 flex items-center justify-center bg-binance-canvas/70 z-10 text-xs font-mono text-binance-muted">
            Loading 3D mesh...
          </div>
        )}
        {!meshData && !loading && (
          <div className="absolute inset-0 flex items-center justify-center text-xs text-binance-muted">
            {meshes.length === 0
              ? language === "vi"
                ? "File .lb hiện tại không chứa 3D Mesh (hãy mở file như city_building_pro.lb hoặc map_building_mesh.lb)."
                : "This .lb bundle has no 3D Mesh assets (try city_building_pro.lb or map_building_mesh.lb)."
              : language === "vi"
                ? "Chọn một 3D Mesh để xem."
                : "Select a 3D Mesh to preview."}
          </div>
        )}
        <canvas
          ref={canvasRef}
          className="w-full h-full block cursor-grab active:cursor-grabbing"
          onContextMenu={(e) => e.preventDefault()}
          onMouseDown={(e) => {
            dragRef.current = {
              active: true,
              mode: e.button === 2 || e.shiftKey ? "pan" : "orbit",
              lastX: e.clientX,
              lastY: e.clientY,
            };
          }}
          onMouseMove={(e) => {
            if (!dragRef.current.active) return;
            const dx = e.clientX - dragRef.current.lastX;
            const dy = e.clientY - dragRef.current.lastY;
            dragRef.current.lastX = e.clientX;
            dragRef.current.lastY = e.clientY;
            const cam = camRef.current;
            if (dragRef.current.mode === "orbit") {
              cam.yaw -= dx * 0.008;
              cam.pitch = Math.max(-1.5, Math.min(1.5, cam.pitch + dy * 0.008));
            } else {
              const scale = cam.dist * 0.0015;
              cam.panX -= dx * scale * Math.cos(cam.yaw);
              cam.panY += dy * scale;
            }
          }}
          onMouseUp={() => {
            dragRef.current.active = false;
          }}
          onMouseLeave={() => {
            dragRef.current.active = false;
          }}
          onWheel={(e) => {
            e.preventDefault();
            const cam = camRef.current;
            const factor = e.deltaY > 0 ? 1.12 : 0.89;
            cam.dist = Math.max(cam.radius * 0.2, Math.min(cam.radius * 30, cam.dist * factor));
          }}
        />
        {meshData && (
          <div className="pointer-events-none absolute bottom-3 left-4 text-[11px] font-mono text-binance-muted/80 bg-binance-card/80 px-2.5 py-1 rounded border border-binance-hairline">
            {language === "vi"
              ? "Kéo trái: Xoay · Kéo phải / Shift: Di chuyển · Cuộn: Phóng to/thu nhỏ"
              : "Left-drag: Orbit · Right-drag / Shift: Pan · Scroll: Zoom"}
          </div>
        )}
        </div>
      </div>
    </div>
  );
}
