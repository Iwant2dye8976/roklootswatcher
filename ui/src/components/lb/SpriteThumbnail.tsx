import { memo, useEffect, useRef } from "react";
import type { LbSpriteMeta } from "../../types";

interface SpriteThumbnailProps {
  atlasImg: HTMLImageElement | null;
  sprite: LbSpriteMeta;
  size?: number;
}

export const SpriteThumbnail = memo(function SpriteThumbnail({
  atlasImg,
  sprite,
  size = 56,
}: SpriteThumbnailProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !atlasImg) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    ctx.clearRect(0, 0, size, size);
    const scale = Math.min(size / sprite.width, size / sprite.height);
    const dw = Math.max(1, Math.round(sprite.width * scale));
    const dh = Math.max(1, Math.round(sprite.height * scale));
    const dx = Math.floor((size - dw) / 2);
    const dy = Math.floor((size - dh) / 2);

    ctx.imageSmoothingEnabled = true;
    ctx.drawImage(
      atlasImg,
      sprite.x,
      sprite.y,
      sprite.width,
      sprite.height,
      dx,
      dy,
      dw,
      dh
    );
  }, [atlasImg, sprite.x, sprite.y, sprite.width, sprite.height, size]);

  return (
    <canvas
      ref={canvasRef}
      width={size}
      height={size}
      className="lb-checkerboard rounded border border-binance-hairline shrink-0"
      style={{ width: size, height: size }}
    />
  );
});
