<script setup lang="ts">
import {
  grid,
  frameAt,
  links,
  jump,
  rebound,
  readClock,
  now,
  type Beat,
  type Grid,
  type Transport,
  type Update,
} from "./timeline";
import { emitTo, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { onMounted, onBeforeUnmount, ref } from "vue";

const canvas = ref<HTMLCanvasElement>();
let ctx: CanvasRenderingContext2D,
  beats: Beat[] = [],
  animation = 0,
  resizeTimer = 0,
  readyTimer = 0,
  observed = false,
  unlisten: UnlistenFn | undefined;

// A resized canvas must stay empty until the detector reports new coordinates.
// In particular the browser must never stretch an old hint over another key.
function resize() {
  cancelAnimationFrame(animation);
  const el = canvas.value;
  if (!el) return;
  const ratio = devicePixelRatio || 1;
  el.width = Math.round(innerWidth * ratio);
  el.height = Math.round(innerHeight * ratio);
  ctx = el.getContext("2d")!;
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  if (!observed) return;
  clearTimeout(resizeTimer);
  resizeTimer = window.setTimeout(() => {
    resizeTimer = 0;
    void emitTo("main", "practice-resize");
  }, 80);
}

// Semi-transparent paired edges, hollow centers. No shadows or additive effects.
function ink(weight: number, alpha = 1) {
  ctx.save();
  ctx.globalAlpha *= alpha;
  ctx.strokeStyle = "rgba(18,28,41,.65)";
  ctx.lineWidth = weight + Math.max(0.75, 1.1 / devicePixelRatio);
  ctx.stroke();
  ctx.strokeStyle = "rgba(203,218,224,.87)";
  ctx.lineWidth = weight;
  ctx.stroke();
  ctx.restore();
}

function mark(x: number, y: number, r: number) {
  ctx.save();
  ctx.translate(x, y);
  ctx.beginPath();
  ctx.moveTo(0, -r * 1.12);
  for (let i = 0; i < 4; i++) {
    const a = (i * Math.PI) / 2;
    ctx.quadraticCurveTo(
      (Math.cos(a) + Math.sin(a)) * 0.23 * r,
      (Math.sin(a) - Math.cos(a)) * 0.23 * r,
      Math.cos(a) * r,
      Math.sin(a) * r * 1.12,
    );
  }
  ctx.closePath();
  ink(Math.max(1.25 / devicePixelRatio, r * 0.17));
  ctx.restore();
}

function follow(geometry: Grid, clock: Transport) {
  const { width: w, height: h, points } = geometry;
  const radius = Math.max(5 / devicePixelRatio, h * 0.094);
  function outline(k: number, factor: number) {
    const width = w * factor,
      height = h * factor;
    const { x, y } = points[k];
    ctx.roundRect(
      x - width / 2,
      y - height / 2,
      width,
      height,
      Math.min(width, height) * 0.17,
    );
  }
  function box(k: number, factor: number, alpha = 1) {
    ctx.beginPath();
    outline(k, factor);
    ink(Math.max(1.2 / devicePixelRatio, h * 0.018), alpha);
  }

  function draw() {
    ctx.clearRect(0, 0, innerWidth, innerHeight);
    ctx.globalAlpha = 0.69;
    ctx.lineJoin = "round";
    ctx.lineCap = "round";
    const t = readClock(clock, now());
    const { target, prev, next, u, index } = frameAt(beats, t);
    const markers: { x: number; y: number }[] = [];
    function path(a: number, b: number, preview: boolean) {
      if (a === b) {
        if (!preview) {
          const p = rebound(
            geometry,
            a,
            index % 2 ? u : 1 - u,
            radius,
            innerHeight,
          );
          if (p) markers.push(p);
        }
        return;
      }
      const arc = jump(points[a], points[b], w, h, innerWidth, innerHeight);
      if (!arc) return;
      ctx.beginPath();
      ctx.moveTo(arc.start.x, arc.start.y);
      ctx.quadraticCurveTo(arc.control.x, arc.control.y, arc.end.x, arc.end.y);
      ink(
        Math.max(1 / devicePixelRatio, h * (preview ? 0.009 : 0.014)),
        preview ? 0.52 : 0.91,
      );
      if (!preview) markers.push(arc.at(u));
    }
    if (target && prev) {
      // Keep the guide lines off the letters on intervening keys, even for long leaps.
      ctx.save();
      ctx.beginPath();
      ctx.rect(0, 0, innerWidth, innerHeight);
      for (let k = 0; k < 15; k++) outline(k, 0.97);
      ctx.clip("evenodd");
      if (next && target.keys.length === 1 && next.keys.length === 1)
        path(target.keys[0], next.keys[0], true);
      for (const p of links(prev, target)) path(p.start, p.end, false);
      ctx.restore();
    }
    // The two outlines meet at the onset. Keep just the edge for a few frames
    // without lighting up the tile, leaving its letter readable.
    if (prev && t - prev.at < 65 * clock.speed) {
      for (const k of prev.keys)
        if (!target?.keys.includes(k))
          box(k, 1, 1 - (t - prev.at) / (65 * clock.speed));
    }
    if (target) {
      for (const k of target.keys) {
        box(k, 1);
        if (u < 0.985) box(k, 0.37 + 0.63 * u);
      }
    }
    for (const p of markers) mark(p.x, p.y, radius);
    if (clock.running && t < clock.duration)
      animation = requestAnimationFrame(draw);
  }

  draw();
}

async function ready() {
  resize();
  unlisten = await listen<Update>("practice-state", ({ payload }) => {
    observed = true;
    clearTimeout(readyTimer);
    if (payload.beats) beats = payload.beats;
    cancelAnimationFrame(animation);
    const geometry = grid(payload, innerWidth, innerHeight);
    if (resizeTimer || !geometry || !beats.length) {
      ctx.clearRect(0, 0, innerWidth, innerHeight);
      return;
    }
    follow(geometry, payload.clock);
  });
  if (!canvas.value) {
    unlisten();
    return;
  }
  // A newly created webview may finish booting before its owner returns from guide_open.
  function announce() {
    if (observed) return;
    void emitTo("main", "practice-ready");
    readyTimer = window.setTimeout(announce, 400);
  }
  announce();
}

onMounted(() => {
  window.addEventListener("resize", resize);
  void ready();
});
onBeforeUnmount(() => {
  clearTimeout(resizeTimer);
  clearTimeout(readyTimer);
  unlisten?.();
  window.removeEventListener("resize", resize);
  cancelAnimationFrame(animation);
});
</script>
<template>
  <canvas ref="canvas" aria-hidden="true" />
</template>
<style scoped>
canvas {
  position: fixed;
  inset: 0;
  width: 100vw;
  height: 100vh;
  pointer-events: none;
}
</style>
