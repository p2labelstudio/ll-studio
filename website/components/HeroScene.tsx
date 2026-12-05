"use client";

import { useEffect, useRef } from "react";
import * as THREE from "three";

/**
 * Hero scene: one giant die-cut label (the page's motif) and a stream of labels
 * travelling along a curve through space, like a roll feeding out of a printer
 * on the other side of the world.
 *
 * Flat materials only (no lights, no gradients, no glow). Depth comes from
 * overlap, scale and perspective.
 */

const PALETTE = ["#9ae187", "#93f1f7", "#f3ea7a", "#fbb65c", "#b9c8ff"];
const W = 1.6;
const H = 1.15;

function labelGeometry(w: number, h: number, r: number, notch: number) {
  const s = new THREE.Shape();
  const x = -w / 2;
  const y = -h / 2;
  s.moveTo(x + r, y);
  s.lineTo(x + w - r, y);
  s.quadraticCurveTo(x + w, y, x + w, y + r);
  // right notch
  s.lineTo(x + w, y + h / 2 - notch);
  s.absarc(x + w, y + h / 2, notch, -Math.PI / 2, Math.PI / 2, true);
  s.lineTo(x + w, y + h - r);
  s.quadraticCurveTo(x + w, y + h, x + w - r, y + h);
  s.lineTo(x + r, y + h);
  s.quadraticCurveTo(x, y + h, x, y + h - r);
  // left notch
  s.lineTo(x, y + h / 2 + notch);
  s.absarc(x, y + h / 2, notch, Math.PI / 2, -Math.PI / 2, true);
  s.lineTo(x, y + r);
  s.quadraticCurveTo(x, y, x + r, y);
  const g = new THREE.ShapeGeometry(s, 16);
  const pos = g.attributes.position;
  const uv = new Float32Array(pos.count * 2);
  for (let i = 0; i < pos.count; i++) {
    uv[i * 2] = (pos.getX(i) + w / 2) / w;
    uv[i * 2 + 1] = (pos.getY(i) + h / 2) / h;
  }
  g.setAttribute("uv", new THREE.BufferAttribute(uv, 2));
  return g;
}

function rng(seed: number) {
  let s = seed;
  return () => {
    s = (s * 1664525 + 1013904223) % 4294967296;
    return s / 4294967296;
  };
}

function bars(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, seed: number) {
  const r = rng(seed);
  let cx = x;
  ctx.fillStyle = "#000";
  while (cx < x + w - 4) {
    const bw = 2 + Math.floor(r() * 5);
    if (r() > 0.42) ctx.fillRect(cx, y, bw, h);
    cx += bw + 2 + Math.floor(r() * 3);
  }
}

function qr(ctx: CanvasRenderingContext2D, x: number, y: number, size: number, seed: number) {
  const n = 21;
  const c = size / n;
  const r = rng(seed);
  ctx.fillStyle = "#000";
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      const inFinder =
        (i < 7 && j < 7) || (i >= n - 7 && j < 7) || (i < 7 && j >= n - 7);
      if (inFinder) continue;
      if (r() > 0.52) ctx.fillRect(x + i * c, y + j * c, c + 0.5, c + 0.5);
    }
  }
  const finder = (fx: number, fy: number) => {
    ctx.fillStyle = "#000";
    ctx.fillRect(x + fx * c, y + fy * c, 7 * c, 7 * c);
    ctx.fillStyle = "#fff";
    ctx.fillRect(x + (fx + 1) * c, y + (fy + 1) * c, 5 * c, 5 * c);
    ctx.fillStyle = "#000";
    ctx.fillRect(x + (fx + 2) * c, y + (fy + 2) * c, 3 * c, 3 * c);
  };
  finder(0, 0);
  finder(n - 7, 0);
  finder(0, n - 7);
}

function makeTexture(variant: number) {
  const cw = 640;
  const ch = Math.round(cw * (H / W));
  const cv = document.createElement("canvas");
  cv.width = cw;
  cv.height = ch;
  const ctx = cv.getContext("2d")!;
  ctx.fillStyle = "#fff";
  ctx.fillRect(0, 0, cw, ch);
  ctx.fillStyle = "#000";
  ctx.textBaseline = "top";
  const font = (px: number, wt = 700) =>
    (ctx.font = `${wt} ${px}px Chillax, "Segoe UI", system-ui, sans-serif`);

  if (variant === 0) {
    font(54);
    ctx.fillText("Orange jam", 44, 40);
    font(30, 500);
    ctx.fillText("250 g · best before 03/2027", 44, 108);
    bars(ctx, 44, 170, 330, 150, 11);
    font(26, 600);
    ctx.fillText("8 901234 567890", 44, 332);
    ctx.fillRect(420, 40, 176, 176);
    ctx.fillStyle = "#fff";
    ctx.fillRect(432, 52, 152, 152);
    ctx.fillStyle = "#000";
    font(78);
    ctx.fillText("$1.80", 424, 270);
  } else if (variant === 1) {
    qr(ctx, 44, 44, 250, 7);
    font(42);
    ctx.fillText("ASSET", 330, 52);
    font(88);
    ctx.fillText("0420", 326, 100);
    font(28, 500);
    ctx.fillText("Workshop · Bay 3", 330, 212);
    ctx.fillRect(44, 330, cw - 88, 14);
    font(26, 600);
    ctx.fillText("Serviced 11/2026", 44, 358);
  } else {
    font(40);
    ctx.fillText("SHIP TO", 44, 36);
    font(54);
    ctx.fillText("A. Rahman", 44, 90);
    font(30, 500);
    ctx.fillText("14 Park Street", 44, 162);
    ctx.fillText("Kolkata 700016", 44, 204);
    ctx.fillRect(44, 262, cw - 88, 6);
    bars(ctx, 44, 290, cw - 88, 96, 29);
    font(24, 600);
    ctx.fillText("LL-2026-1120-00417", 44, 398);
  }
  const t = new THREE.CanvasTexture(cv);
  t.colorSpace = THREE.SRGBColorSpace;
  t.anisotropy = 4;
  return t;
}

export default function HeroScene() {
  const hostRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;

    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true, powerPreference: "high-performance" });
    } catch {
      host.dataset.fallback = "true";
      return;
    }
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    renderer.setClearColor(0x000000, 0);
    host.appendChild(renderer.domElement);
    renderer.domElement.style.display = "block";

    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(34, 1, 0.1, 80);
    camera.position.set(0, 0, 9.5);

    const rig = new THREE.Group();
    scene.add(rig);

    const geo = labelGeometry(W, H, 0.14, 0.085);
    const textures = [0, 1, 2].map(makeTexture);

    // Giant label: the motif, flat accent colour, cropped by the viewport.
    const hero = new THREE.Mesh(
      geo,
      new THREE.MeshBasicMaterial({ color: "#93f1f7", map: textures[0], side: THREE.DoubleSide }),
    );
    rig.add(hero);

    // Stream of labels along a curve.
    const curve = new THREE.CatmullRomCurve3(
      [
        new THREE.Vector3(0.6, -5.2, 4.2),
        new THREE.Vector3(1.6, -2.6, 3.4),
        new THREE.Vector3(2.8, -0.8, 3),
        new THREE.Vector3(4.8, 0.9, 2.8),
        new THREE.Vector3(7.2, 2.6, 2.6),
        new THREE.Vector3(11, 5.2, 2.8),
      ],
      false,
      "catmullrom",
      0.5,
    );
    const N = 10;
    const stream: THREE.Mesh[] = [];
    for (let i = 0; i < N; i++) {
      const m = new THREE.Mesh(
        geo,
        new THREE.MeshBasicMaterial({
          color: PALETTE[i % PALETTE.length],
          map: textures[i % 3],
          side: THREE.DoubleSide,
        }),
      );
      stream.push(m);
      rig.add(m);
    }

    const X = new THREE.Vector3();
    const Y = new THREE.Vector3();
    const Z = new THREE.Vector3();
    const UP = new THREE.Vector3(0, 1, 0);
    const P = new THREE.Vector3();
    const basis = new THREE.Matrix4();
    const roll = new THREE.Quaternion();
    const rollAxis = new THREE.Vector3(1, 0, 0);

    const placeStream = (time: number, speed: number) => {
      for (let i = 0; i < N; i++) {
        const u = (((i / N + time * speed) % 1) + 1) % 1;
        curve.getPointAt(u, P);
        curve.getTangentAt(u, X).normalize();
        Z.crossVectors(X, UP).normalize();
        Y.crossVectors(Z, X).normalize();
        basis.makeBasis(X, Y, Z);
        const m = stream[i];
        m.position.copy(P);
        m.quaternion.setFromRotationMatrix(basis);
        roll.setFromAxisAngle(rollAxis, (u - 0.5) * 0.9 + Math.sin(u * 5) * 0.12);
        m.quaternion.multiply(roll);
        const s = 0.38 + 0.5 * Math.sin(u * Math.PI) ** 0.7;
        m.scale.setScalar(s);
      }
    };

    const state = { px: 0, py: 0, tx: 0, ty: 0, scroll: 0, narrow: false, visible: true, baseY: 0 };

    const layout = () => {
      const w = host.clientWidth || 1;
      const h = host.clientHeight || 1;
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
      state.narrow = camera.aspect < 0.85;
      camera.position.z = 9.5;
      const halfH = camera.position.z * Math.tan(THREE.MathUtils.degToRad(camera.fov / 2));
      const halfW = halfH * camera.aspect;
      if (state.narrow) {
        const f = (camera.position.z + 2) / camera.position.z; // perspective compensation for depth
        const shapeW = halfW * 1.7 * f;
        hero.scale.setScalar(shapeW / W);
        state.baseY = -halfH * 0.62 * f;
        hero.position.set(halfW * 0.1 * f, state.baseY, -2);
      } else {
        const f = (camera.position.z + 3) / camera.position.z;
        const shapeW = halfW * 1.0 * f;
        hero.scale.setScalar(shapeW / W);
        state.baseY = 0.1;
        hero.position.set((halfW * 0.28 + halfW * 0.46) * f, state.baseY, -3);
      }
      camera.updateProjectionMatrix();
    };

    layout();
    const ro = new ResizeObserver(layout);
    ro.observe(host);

    const onMove = (e: PointerEvent) => {
      const r = host.getBoundingClientRect();
      state.tx = ((e.clientX - r.left) / r.width - 0.5) * 2;
      state.ty = ((e.clientY - r.top) / r.height - 0.5) * 2;
    };
    const onScroll = () => {
      const r = host.getBoundingClientRect();
      state.scroll = Math.min(1, Math.max(0, -r.top / Math.max(1, r.height)));
    };
    window.addEventListener("pointermove", onMove, { passive: true });
    window.addEventListener("scroll", onScroll, { passive: true });
    onScroll();

    const io = new IntersectionObserver(([e]) => (state.visible = e.isIntersecting), { threshold: 0 });
    io.observe(host);

    const heroBase = hero.rotation.clone();
    const timer = new THREE.Timer();
    let raf = 0;
    let t = 0;

    const frame = () => {
      raf = requestAnimationFrame(frame);
      if (!state.visible || document.hidden) return;
      timer.update();
      const dt = Math.min(timer.getDelta(), 0.05);
      t += dt;
      state.px += (state.tx - state.px) * 0.05;
      state.py += (state.ty - state.py) * 0.05;
      const sc = state.scroll;

      rig.rotation.y = state.px * 0.12 - sc * 0.5;
      rig.rotation.x = state.py * 0.07;
      rig.position.y = sc * 2.4;
      camera.position.x = state.px * 0.25;

      hero.rotation.set(
        heroBase.x + 0.1 + Math.sin(t * 0.45) * 0.05 + state.py * 0.05,
        heroBase.y - 0.42 + Math.sin(t * 0.33) * 0.07 + state.px * 0.1 + sc * 0.9,
        heroBase.z - 0.1 + Math.sin(t * 0.27) * 0.03,
      );
      hero.position.y = state.baseY + Math.sin(t * 0.6) * 0.06;

      placeStream(t, 0.012 + sc * 0.03);
      renderer.render(scene, camera);
    };

    if (reduce) {
      placeStream(0.15, 0);
      hero.rotation.set(0.1, -0.42, -0.1);
      renderer.render(scene, camera);
      const re = () => renderer.render(scene, camera);
      window.addEventListener("resize", re);
      return () => {
        window.removeEventListener("resize", re);
        window.removeEventListener("pointermove", onMove);
        window.removeEventListener("scroll", onScroll);
        ro.disconnect();
        io.disconnect();
        renderer.dispose();
        renderer.domElement.remove();
      };
    }

    frame();

    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("scroll", onScroll);
      ro.disconnect();
      io.disconnect();
      textures.forEach((x) => x.dispose());
      geo.dispose();
      stream.forEach((m) => (m.material as THREE.Material).dispose());
      (hero.material as THREE.Material).dispose();
      renderer.dispose();
      renderer.domElement.remove();
    };
  }, []);

  return <div ref={hostRef} className="hero-canvas" aria-hidden="true" />;
}
