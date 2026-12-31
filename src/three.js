(() => {
const G = globalThis;
const PER_THING = 4000;
const LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const n = (v) => +(+v || 0).toFixed(5);
const vec = (...v) => v.map(n).join(" ");
const packed = (array) => {
  const b = new Uint8Array(array.buffer, array.byteOffset, array.byteLength), out = [];
  for (let i = 0; i < b.length; i += 3) {
    const v = b[i] << 16 | (b[i + 1] ?? 0) << 8 | (b[i + 2] ?? 0);
    out.push(LETTERS[v >> 18] + LETTERS[v >> 12 & 63] + (i + 1 < b.length ? LETTERS[v >> 6 & 63] : "=") + (i + 2 < b.length ? LETTERS[v & 63] : "="));
  }
  return out.join("");
};
const apply = (e, x, y, z, w = 1) => [e[0] * x + e[4] * y + e[8] * z + e[12] * w, e[1] * x + e[5] * y + e[9] * z + e[13] * w, e[2] * x + e[6] * y + e[10] * z + e[14] * w];
const times = (a, b) => { const o = []; for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) o.push(a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3]); return o; };
const sub = (a, b) => a.map((v, i) => v - b[i]), dot = (a, b) => a.reduce((s, v, i) => s + v * b[i], 0), size = (a) => Math.hypot(...a);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (a) => { const l = size(a) || 1; return a.map((v) => v / l); };
const hex = (rgb) => "#" + rgb.map((v) => { const c = Math.min(1, Math.max(0, v)), s = c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055; return Math.round(s * 255).toString(16).padStart(2, "0"); }).join("");
let flat = false;
const line = (v) => v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
const rgb = (c) => flat ? [line(c.r), line(c.g), line(c.b)] : [c.r, c.g, c.b];
const DEG = 180 / Math.PI;

const placed = (e, was) => {
  const cols = [[e[0], e[1], e[2]], [e[4], e[5], e[6]], [e[8], e[9], e[10]]], scale = cols.map(size);
  if (dot(cross(cols[0], cols[1]), cols[2]) < 0) scale[0] = -scale[0];
  const m = cols.map((c, i) => c.map((v) => v / (scale[i] || 1)));
  const x = Math.asin(Math.max(-1, Math.min(1, -m[2][1])));
  let turn = Math.abs(m[2][1]) < 0.9999999 ? [x, Math.atan2(m[2][0], m[2][2]), Math.atan2(m[0][1], m[1][1])] : [x, Math.atan2(-m[0][2], m[0][0]), 0];
  turn = turn.map((v) => v * DEG);
  if (was) {
    const near = (t) => t.map((v, i) => v + 360 * Math.round((was[i] - v) / 360));
    const off = (t) => t.reduce((s, v, i) => s + Math.abs(v - was[i]), 0);
    const one = near(turn), two = near([180 - turn[0], turn[1] + 180, turn[2] + 180]);
    turn = off(two) < off(one) - 1e-6 ? two : one;
  }
  return { pos: [e[12], e[13], e[14]], turn, scale };
};

const read = (a, i, c) => {
  if (a.getX) return c === 0 ? a.getX(i) : c === 1 ? a.getY(i) : a.getZ(i);
  return a.array[i * a.itemSize + c];
};
const list = (a, width) => {
  const out = new Float32Array(a.count * width);
  for (let i = 0; i < a.count; i++) for (let c = 0; c < width; c++) out[i * width + c] = read(a, i, c);
  return out;
};
const part = (g, group) => {
  const all = g.index ? g.index.count : g.attributes.position.count;
  const from = Math.max(g.drawRange?.start ?? 0, group?.start ?? 0), to = Math.min(all, (g.drawRange?.start ?? 0) + (g.drawRange?.count ?? Infinity), group ? group.start + group.count : Infinity);
  const out = [];
  for (let i = from; i < to; i++) out.push(g.index ? g.index.getX(i) : i);
  return out;
};
const FELT = ["normalMap", "roughnessMap", "metalnessMap", "aoMap"];
const laid = (m) => m.map ?? FELT.map((k) => m[k]).find((t) => t);
const place = (t) => { if (t?.matrixAutoUpdate) t.updateMatrix(); return t ? `${t.flipY} ${t.matrix?.elements.map(n)}` : ""; };
const solid = (g, group, m) => {
  const p = g.attributes.position, uv = g.attributes.uv, col = m.vertexColors && g.attributes.color, use = part(g, group);
  let pos = list(p, 3), nor = g.attributes.normal && !m.flatShading ? list(g.attributes.normal, 3) : null, uvs = null, tri = Uint32Array.from(use.slice(0, use.length - use.length % 3)), tint = null;
  if (uv) {
    const t = laid(m); if (t?.matrixAutoUpdate) t.updateMatrix(); const e = t?.matrix?.elements;
    uvs = new Float32Array(p.count * 2);
    for (let i = 0; i < p.count; i++) {
      const u = read(uv, i, 0), v = read(uv, i, 1), x = e ? e[0] * u + e[3] * v + e[6] : u, y = e ? e[1] * u + e[4] * v + e[7] : v;
      uvs[i * 2] = x; uvs[i * 2 + 1] = t && t.flipY === false ? y : 1 - y;
    }
  }
  if (col) {
    tint = new Uint8Array(tri.length);
    for (let i = 0; i < tri.length; i += 3) for (let c = 0; c < 3; c++) tint[i + c] = Math.round(255 * Math.min(1, Math.max(0, (read(col, tri[i], c) + read(col, tri[i + 1], c) + read(col, tri[i + 2], c)) / 3)));
  }
  if (m.side === 1) for (let i = 0; i < tri.length; i += 3) [tri[i], tri[i + 1]] = [tri[i + 1], tri[i]];
  if (m.side === 1 && nor) nor = nor.map((v) => -v);
  return [pos, nor, uvs, tri, tint];
};
const lines = (pairs, thick) => {
  const pos = [], tri = [], tint = [];
  for (const [a, b, c] of pairs) {
    const way = unit(sub(b, a)), side = unit(cross(way, Math.abs(way[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0])), up = cross(way, side), at = pos.length / 3;
    for (const end of [a, b]) for (let k = 0; k < 3; k++) { const s = Math.sin(k * 2.0944) * thick, q = Math.cos(k * 2.0944) * thick; for (let i = 0; i < 3; i++) pos.push(end[i] + side[i] * s + up[i] * q); }
    for (let k = 0; k < 3; k++) { const j = (k + 1) % 3; tri.push(at + k, at + j, at + 3 + k, at + j, at + 3 + j, at + 3 + k); for (let i = 0; i < 2; i++) tint.push(...c); }
  }
  return [Float32Array.from(pos), null, null, Uint32Array.from(tri), Uint8Array.from(tint.map((v) => Math.round(255 * Math.min(1, Math.max(0, v)))))];
};
const dots = (points, r) => {
  const pos = [], tri = [], tint = [], o = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]], f = [[0, 2, 4], [2, 1, 4], [1, 3, 4], [3, 0, 4], [2, 0, 5], [1, 2, 5], [3, 1, 5], [0, 3, 5]];
  for (const [p, c] of points) { const at = pos.length / 3; for (const d of o) pos.push(p[0] + d[0] * r, p[1] + d[1] * r, p[2] + d[2] * r); for (const t of f) { tri.push(at + t[0], at + t[1], at + t[2]); tint.push(...c); } }
  return [Float32Array.from(pos), null, null, Uint32Array.from(tri), Uint8Array.from(tint.map((v) => Math.round(255 * Math.min(1, Math.max(0, v)))))];
};

G.__threeSky = () => {
  const made = () => ({ texture: { isTexture: true, dispose() {} }, dispose() {} });
  return { fromScene: made, fromEquirectangular: made, fromCubemap: made, compileCubemapShader() {}, compileEquirectangularShader() {}, dispose() {} };
};

G.__three = (given = {}) => {
  const { document: doc, __page: page } = G, stop = (what, way) => { throw new page.Wrong(`${what} can't be drawn from three.js. ${way}`); };
  const told = new Set(), warn = (text) => told.add(text);
  const canvas = given.canvas ?? doc.createElement("canvas");
  const world = new Map(), things = new Map(), shapes = new Map(), names = new Map(), skins = new Map();
  let clear = { r: 0, g: 0, b: 0 }, clearAlpha = given.alpha ? 0 : 1, wide = canvas.width || 300, high = canvas.height || 150, ratio = 1, weight = 0, seen = -1, drawnOf = null;
  const mark = (tracks, key, value) => {
    const f = page.now(), t = tracks.get(key);
    if (!t) { tracks.set(key, [[f, value]]); return; }
    const last = t[t.length - 1];
    if (last[0] === f) last[1] = value; else if (last[1] !== value) t.push([f, value]);
  };
  const named = (o) => { const base = (o.name || o.type || "thing").replace(/[^\w-]+/g, "-").replace(/^(?=\d)/, "n"), k = names.get(base) ?? 0; names.set(base, k + 1); return k || !o.name ? `${base}-${k + 1}` : base; };
  const keep = (key, make) => {
    if (!shapes.has(key)) {
      const made = make(), text = made.map((a) => a ? packed(a) : "").join("|");
      weight += text.length;
      if (weight > 200e6) stop("a three.js scene whose shapes change on more than 200 MB of points", "Change fewer points per frame, or move and scale whole objects");
      shapes.set(key, { id: `r${shapes.size}`, text });
    }
    return shapes.get(key).id;
  };
  const look = (o, m, legacy) => {
    const kind = m.type, out = {};
    if (m.isShaderMaterial || m.isRawShaderMaterial || m.isNodeMaterial) stop(`${kind} on ${o.name || o.type}`, "Own shaders do not run here. Use MeshStandardMaterial with a map, or write the thing as <mesh surface=\"...\"> in a <world>");
    if (["MeshNormalMaterial", "MeshDepthMaterial", "MeshDistanceMaterial", "MeshMatcapMaterial"].includes(kind)) stop(kind, "It shows directions, not a look. Use MeshStandardMaterial");
    const who = `${kind} on ${o.name || o.type}`;
    if (Object.hasOwn(m, "onBeforeCompile")) stop(`onBeforeCompile of ${who}`, "Own shaders do not run here. Use MeshStandardMaterial with a map, or write the thing as <mesh surface=\"...\"> in a <world>");
    if (m.clippingPlanes?.length || it.clippingPlanes.length) stop(`clippingPlanes of ${who}`, "Cut the geometry, or cover the part");
    if (m.blending > 1) stop(`${{ 2: "AdditiveBlending", 3: "SubtractiveBlending", 4: "MultiplyBlending" }[m.blending] ?? "CustomBlending"} of ${who}`, "Use NormalBlending with a brighter colour, or lay a second canvas over it with mix-blend-mode: screen");
    if (m.depthTest === false) stop(`depthTest: false of ${who}`, "Move the thing nearer to the camera, or lay a second canvas over the first");
    const file = (t) => { const pic = t?.image ?? t?.source?.data; return pic?.localName === "img" ? pic.getAttribute("src") : null; };
    const felt = {};
    for (const k of FELT) if (m[k] && kind !== "MeshBasicMaterial") {
      const src = file(m[k]);
      if (!src) warn(`${k} of ${who} is left out: it is no picture file. Save it as a file and load it with TextureLoader`);
      else if (place(m[k]) !== place(laid(m))) warn(`${k} of ${who} is left out: its repeat, offset or flipY differs from the map's. Give both the same`);
      else felt[k] = src;
    }
    for (const k of ["bumpMap", "lightMap", "emissiveMap", "specularMap", "clearcoatNormalMap"]) if (m[k]) warn(`${k} of ${who} is left out: map, normalMap, roughnessMap, metalnessMap and aoMap are drawn`);
    for (const k of ["alphaMap", "displacementMap"]) if (m[k]) stop(`material.${k}`, "Use a map with transparent places, or change the points of the geometry");
    out.color = m.color ? hex(rgb(m.color)) : "#ffffff";
    if (m.map) {
      const pic = m.map.image ?? m.map.source?.data, src = pic?.localName === "img" && pic.getAttribute("src");
      if (src) out.texture = src;
      else if (pic?.paint) {
        const text = pic.paint().join(""), had = skins.get(pic);
        if (had && had.text !== text && m.map.version !== had.version) stop("a CanvasTexture whose picture changes over time", "Draw it once, or lay a <canvas> over the scene");
        if (text) skins.set(pic, { text, version: m.map.version });
        if (text) out["data-raw-skin"] = pic;
      } else if (m.map.image !== undefined && !pic) out.color ??= "#ffffff";
      else stop(`a ${m.map.isDataTexture ? "DataTexture" : m.map.isVideoTexture ? "VideoTexture" : "texture"} that is no picture file`, "Save the picture as a file and load it with TextureLoader, or draw it on a canvas");
    }
    const plain = !!(m.isMeshBasicMaterial || m.isLineBasicMaterial || m.isPointsMaterial);
    const shone = m.emissive && !m.emissiveMap ? rgb(m.emissive).map((v) => v * (m.emissiveIntensity ?? 1)) : [0, 0, 0];
    if (plain) out["data-raw-plain"] = "";
    else if (Math.max(...shone) > 0.4) { out.color = hex(shone.map((v, i) => v + 0.3 * (m.color ? rgb(m.color)[i] : 0))); out.glow = ""; out.light = "off"; }
    else if (Math.max(...shone) > 0) out.color = hex(rgb(m.color).map((v, i) => v + shone[i]));
    if (!plain) {
      const rough = m.roughnessMap && !felt.roughnessMap ? 0.6 * (m.roughness ?? 1) : m.roughness ?? (m.shininess !== undefined ? 1 - Math.min(0.95, Math.log2(1 + m.shininess) / 10) : 1);
      out.shine = n(Math.max((1 - rough) * 0.95, (m.clearcoat ?? 0) * 0.95)); out.metal = n(m.metalnessMap && !felt.metalnessMap ? 0 : m.metalness ?? 0);
      if (felt.roughnessMap || felt.metalnessMap || felt.aoMap) {
        out["data-raw-feel"] = [felt.roughnessMap, felt.metalnessMap, felt.aoMap, n(rough), n(m.metalness ?? 0), n(felt.aoMap ? m.aoMapIntensity ?? 1 : 0)].map((v) => v ?? "").join("|");
        delete out.shine; delete out.metal;
      }
      if (felt.normalMap) out["data-raw-bump"] = [felt.normalMap, n(m.normalScale?.x ?? 1), n((m.normalScale?.y ?? 1) * (m.normalMap.flipY === false ? -1 : 1))].join("|");
      if (m.transmission > 0.3) out.glass = String(n(Math.min(2.4, Math.max(1, m.ior ?? 1.5))));
    }
    return out;
  };
  const thing = (key, o, attrs, m, e, alpha) => {
    let x = things.get(key);
    if (!x) { x = { id: named(o), tracks: new Map(), first: page.now(), turn: null }; things.set(key, x); if (things.size > PER_THING) stop(`${things.size} separate things in one three.js scene`, `The most is ${PER_THING}. Merge the ones that do not move by themselves`); }
    const p = placed(e, x.turn); x.turn = p.turn; x.seen = page.now();
    for (const [k, v] of Object.entries(attrs)) mark(x.tracks, k, v);
    mark(x.tracks, "pos", vec(...p.pos)); mark(x.tracks, "turn", vec(...p.turn)); mark(x.tracks, "scale", vec(...p.scale));
    mark(x.tracks, "opacity", String(n(alpha)));
  };
  const stamp = (g, extra = "") => `${g.uuid} ${Object.entries(g.attributes).map(([k, a]) => a.version ?? a.data?.version ?? 0)} ${g.index?.version ?? 0} ${g.drawRange?.start} ${g.drawRange?.count} ${extra}`;

  const it = {
    domElement: canvas, isWebGLRenderer: true, autoClear: true, autoClearColor: true, autoClearDepth: true, sortObjects: true, shadowMap: { enabled: false, type: 1, autoUpdate: true }, toneMapping: 0, toneMappingExposure: 1, outputColorSpace: "srgb", clippingPlanes: [], localClippingEnabled: false,
    capabilities: { isWebGL2: true, maxTextures: 16, maxTextureSize: 16384, precision: "highp", getMaxAnisotropy: () => 16, getMaxPrecision: (v) => v }, extensions: { has: () => true, get: () => null, init() {} }, info: { render: { calls: 0, triangles: 0, frame: 0 }, memory: { geometries: 0, textures: 0 }, reset() {} }, xr: { enabled: false, isPresenting: false, addEventListener() {}, setAnimationLoop() {} }, properties: { get: () => ({}) }, state: { buffers: {} },
    setPixelRatio(r) { ratio = r || 1; }, getPixelRatio: () => ratio,
    setSize(w, h, css) { wide = w; high = h; canvas.width = Math.floor(w * ratio); canvas.height = Math.floor(h * ratio); if (css !== false) { canvas.style.width = `${w}px`; canvas.style.height = `${h}px`; } },
    getSize: (v) => v.set(wide, high), getDrawingBufferSize: (v) => v.set(wide * ratio, high * ratio),
    setClearColor(c, a = 1) { clear = typeof c === "object" ? { r: c.r, g: c.g, b: c.b } : it.hue(c); clearAlpha = a; }, getClearColor: (v) => v.setRGB ? v.setRGB(clear.r, clear.g, clear.b) : v, setClearAlpha(a) { clearAlpha = a; }, getClearAlpha: () => clearAlpha,
    hue(c) { if (typeof c === "string") { const h = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(c); if (!h) stop(`setClearColor("${c}")`, "Write the colour as 0x112233 or \"#112233\""); c = parseInt(h[1].length === 3 ? [...h[1]].map((v) => v + v).join("") : h[1], 16); } return { r: line((c >> 16 & 255) / 255), g: line((c >> 8 & 255) / 255), b: line((c & 255) / 255) }; },
    setViewport(x, y, w, h) { if (x?.isVector4) ({ x, y, z: w, w: h } = x); if (x || y || Math.abs(w - wide) > 1 || Math.abs(h - high) > 1) stop("renderer.setViewport() for a part of the picture", "Use one renderer and one canvas for each view"); }, setScissor() {}, setScissorTest(on) { if (on) stop("renderer.setScissorTest(true)", "Use one renderer and one canvas for each view"); },
    setRenderTarget(t) { if (t) stop("drawing a three.js scene into a texture (setRenderTarget, EffectComposer)", "Render straight to the canvas, and put CSS filter effects on it: filter: bloom(0.4) vignette(0.3)"); }, getRenderTarget: () => null,
    clear() {}, clearDepth() {}, clearColor() {}, clearStencil() {}, compile() {}, compileAsync: async () => {}, dispose() {}, forceContextLoss() {}, resetState() {}, initTexture() {}, getContextAttributes: () => ({ alpha: !!given.alpha }),
    getContext() { stop("renderer.getContext()", "There is no WebGL behind this renderer: the engine draws the scene itself"); },
    readRenderTargetPixels() { stop("readRenderTargetPixels", "The picture is not there while the script runs"); },
    setAnimationLoop(f) { it.loop = f; if (f && !it.going) { it.going = true; const again = (t) => { if (!it.loop) { it.going = false; return; } G.requestAnimationFrame(again); it.loop(t); }; G.requestAnimationFrame(again); } },
    render(scene, camera) {
      const f = page.now(), release = +(G.__THREE__ ?? 0);
      flat = release < 152 && (it.outputEncoding ?? 3000) === 3000;
      const old = release < 155 || it.useLegacyLights === true;
      if (scene.overrideMaterial) stop("scene.overrideMaterial", "Give the material to each mesh");
      if (seen === f && !it.autoClear && drawnOf !== scene) stop("a second scene over the first (autoClear = false)", "Put both into one scene, or use a second renderer with { alpha: true } and lay its canvas over the first");
      drawnOf = scene;
      if (seen === f) for (const x of things.values()) if (x.seen === f) x.seen = -1;
      seen = f;
      if (release < 144 ? scene.autoUpdate !== false : scene.matrixWorldAutoUpdate !== false) scene.updateMatrixWorld();
      if (!camera.parent) camera.updateMatrixWorld();
      it.info.render.frame++;
      const c = camera.matrixWorld.elements, eye = [c[12], c[13], c[14]], ahead = unit([-c[8], -c[9], -c[10]]), up = unit([c[4], c[5], c[6]]);
      const level = unit(cross(ahead, Math.abs(ahead[1]) > 0.99999 ? [0, 0, -1] : [0, 1, 0])), lean = Math.asin(Math.max(-1, Math.min(1, dot(up, level)))) * DEG;
      let fov, from = eye;
      if (camera.isPerspectiveCamera) fov = 2 * Math.atan(Math.tan(camera.fov / 2 / DEG) / (camera.zoom || 1)) * DEG;
      else if (camera.isOrthographicCamera) { const tall = (camera.top - camera.bottom) / (camera.zoom || 1), far = tall * 50; fov = 2 * Math.atan(tall / 2 / far) * DEG; const mid = far - (camera.near + Math.min(camera.far, camera.near + tall * 4)) / 2; from = eye.map((v, i) => v - ahead[i] * mid); }
      else stop(`a camera of the kind ${camera.type}`, "Use a PerspectiveCamera or an OrthographicCamera");
      mark(world, "camera", vec(...from)); mark(world, "look", vec(...from.map((v, i) => v + ahead[i] * 10))); mark(world, "fov", String(n(fov)));
      if (Math.abs(lean) > 0.05 || world.has("data-raw-lean")) mark(world, "data-raw-lean", String(n(lean)));
      const back = scene.background;
      if (back?.isTexture) stop("scene.background with a picture", "Put an <img> behind the canvas and make the renderer with { alpha: true }");
      mark(world, "background", back?.isColor ? hex(rgb(back)) : clearAlpha > 0 ? hex(rgb(clear)) : "transparent");
      if (scene.fog) mark(world, "haze", String(n(scene.fog.isFogExp2 ? 1 / Math.max(1e-6, scene.fog.density) : (scene.fog.near + scene.fog.far) / 2 / 0.8326)));
      const sky = [0, 0, 0], ground = [0, 0, 0], suns = [], bulbs = [], drawn = [], share = old ? 1 : 1 / Math.PI;
      (function walk(o) {
        if (o.visible === false) return;
        if (!o.layers || !camera.layers || o.layers.test(camera.layers)) {
          if (o.isLight) {
            const l = rgb(o.color).map((v) => v * o.intensity * share), at = [o.matrixWorld.elements[12], o.matrixWorld.elements[13], o.matrixWorld.elements[14]];
            if (o.isAmbientLight || o.isLightProbe) l.forEach((v, i) => { sky[i] += v; ground[i] += v; });
            else if (o.isHemisphereLight) { l.forEach((v, i) => { sky[i] += v; }); rgb(o.groundColor).forEach((v, i) => { ground[i] += v * o.intensity * share; }); }
            else if (o.isDirectionalLight) { o.target.updateMatrixWorld?.(); const t = o.target.matrixWorld.elements; suns.push([l, unit(sub(at, [t[12], t[13], t[14]]))]); }
            else if (o.isRectAreaLight) stop("a RectAreaLight", "Use a SpotLight at the same place");
            else bulbs.push([o, l, at]);
          } else if (o.isMesh || o.isLine || o.isPoints || o.isSprite) drawn.push(o);
        }
        for (const k of o.children) walk(k);
      })(scene);
      if (scene.environment) for (let i = 0; i < 3; i++) { sky[i] += 1.1 * (scene.environmentIntensity ?? 1); ground[i] += 0.75 * (scene.environmentIntensity ?? 1); }
      const tone = it.toneMapping ? it.toneMappingExposure * 0.85 : 1;
      suns.sort((a, b) => Math.max(...b[0]) - Math.max(...a[0]));
      for (const [l] of suns.slice(1)) l.forEach((v, i) => { sky[i] += v * 0.35; ground[i] += v * 0.2; });
      mark(world, "sun", suns.length ? vec(...suns[0][1].map((v) => v * 10)) : "0 10 0.01");
      mark(world, "sunlight", hex((suns[0]?.[0] ?? [0, 0, 0]).map((v) => v * tone / 0.95)));
      mark(world, "sky", hex(sky.map((v) => v * tone / 0.55))); mark(world, "ground", hex(ground.map((v) => v * tone / 0.55)));
      const mids = drawn.map((o) => { const e = o.matrixWorld.elements; return [e[12], e[13], e[14]]; }), shade = !!it.shadowMap.enabled;
      bulbs.forEach(([o, l, at], i) => {
        const key = o.uuid;
        if (i >= 8) stop("more than 8 point and spot lights", "Leave out the weakest");
        let x = things.get(key);
        if (!x) { const near = mids.length ? mids.map((p) => size(sub(p, at))).sort((a, b) => a - b)[mids.length >> 1] : 3; x = { id: named(o), tag: "light", tracks: new Map(), first: f, near: Math.max(0.3, near) }; things.set(key, x); }
        x.seen = f;
        const reach = o.distance > 0 ? o.distance : x.near * 3, q = x.near / reach, fall = Math.max(0.05, (1 - q * q) ** 2 * (o.isSpotLight ? 1 / (1 + 6 * q * q) : 1.35 / (0.8 + 5 * q * q))), top = Math.max(...l, 1e-6);
        const strength = top * tone / Math.max(0.05, x.near) ** (o.decay ?? 2) / fall / (o.isSpotLight ? 0.7 : 1);
        mark(x.tracks, "pos", vec(...at)); mark(x.tracks, "color", hex(l.map((v) => v / top))); mark(x.tracks, "power", String(n(strength))); mark(x.tracks, "reach", String(n(reach)));
        if (o.isSpotLight) { o.target.updateMatrixWorld?.(); const t = o.target.matrixWorld.elements; mark(x.tracks, "to", vec(t[12], t[13], t[14])); mark(x.tracks, "cone", String(n(o.angle * 2 * DEG))); mark(x.tracks, "beam", "0"); }
      });
      const px = 2 * Math.tan(fov / 2 / DEG) / Math.max(1, high);
      for (const o of drawn) {
        const g = o.geometry, e = o.matrixWorld.elements;
        if (o.isSprite) stop("a Sprite", "Write the words or the picture as an element over the canvas, or use a PlaneGeometry");
        if (o.isSkinnedMesh) stop("a SkinnedMesh (a figure with bones)", "Use the figure's own file: <model src=\"figure.glb\" play=\"Walk\"/> in a <world>");
        if (!g?.attributes?.position) continue;
        const mats = Array.isArray(o.material) ? o.material : [o.material], cuts = Array.isArray(o.material) ? g.groups : [null];
        cuts.forEach((group, i) => {
          const m = mats[group ? group.materialIndex : 0];
          if (!m || m.visible === false) return;
          const attrs = look(o, m, old), far = Math.max(0.01, size(sub([e[12], e[13], e[14]], eye))), scale = Math.max(1e-6, Math.cbrt(Math.abs(o.matrixWorld.determinant())));
          let id;
          if (o.isLine || (m.wireframe && o.isMesh)) {
            id = keep(stamp(g, `line ${i} ${n(Math.log2(far / scale) | 0)}`), () => {
              const p = g.attributes.position, col = m.vertexColors && g.attributes.color, use = part(g, group), at = (k) => [read(p, k, 0), read(p, k, 1), read(p, k, 2)], tint = (k) => col ? [read(col, k, 0), read(col, k, 1), read(col, k, 2)] : [1, 1, 1], pairs = [];
              const far0 = m.isLineDashedMaterial && g.attributes.lineDistance, dash = m.dashSize ?? 3, whole = dash + (m.gapSize ?? 1);
              if (m.isLineDashedMaterial && !far0) warn(`${m.type} on ${o.name || o.type} needs line.computeLineDistances(), without it the line is solid`);
              const cut = (i, j, to, at, tint) => {
                const a = at(i), b = at(j), c = tint(i);
                if (!far0) { to.push([a, b, c]); return; }
                const s = read(far0, i, 0) * (m.scale ?? 1), e = read(far0, j, 0) * (m.scale ?? 1), long = e - s || 1, on = (d) => a.map((v, k) => v + (b[k] - v) * (d - s) / long);
                if ((e - s) / whole > 5000) stop(`${m.type} with more than 5000 dashes in one line`, "Make dashSize larger");
                for (let d = Math.floor(s / whole) * whole; d < e; d += whole) { const from = Math.max(s, d), to2 = Math.min(e, d + dash); if (to2 > from) to.push([on(from), on(to2), c]); }
              };
              if (o.isMesh) { const once = new Set(); for (let k = 0; k + 2 < use.length; k += 3) for (const [a, b] of [[0, 1], [1, 2], [2, 0]]) { const [x, y] = [use[k + a], use[k + b]].sort((q, w) => q - w); if (once.has(x * 4e6 + y)) continue; once.add(x * 4e6 + y); pairs.push([at(x), at(y), tint(x)]); } }
              else for (let k = 0; k + 1 < use.length; k += o.isLineSegments ? 2 : 1) cut(use[k], use[k + 1], pairs, at, tint);
              if (o.isLineLoop && use.length > 2) pairs.push([at(use[use.length - 1]), at(use[0]), tint(use[0])]);
              return lines(pairs.filter(([a, b]) => size(sub(a, b)) > 1e-9), far * px * 0.6 * (m.linewidth || 1) / scale);
            });
          } else if (o.isPoints) {
            const r = (m.sizeAttenuation === false ? m.size * px * far : camera.isOrthographicCamera ? m.size * px * far : m.size * Math.tan(fov / 2 / DEG)) / 1.42 / scale;
            id = keep(stamp(g, `dots ${n(r)}`), () => { const p = g.attributes.position, col = m.vertexColors && g.attributes.color; return dots(part(g, null).map((k) => [[read(p, k, 0), read(p, k, 1), read(p, k, 2)], col ? [read(col, k, 0), read(col, k, 1), read(col, k, 2)] : [1, 1, 1]]), r); });
          } else {
            if (g.morphAttributes?.position && o.morphTargetInfluences?.some((v) => v)) {
              const how = o.morphTargetInfluences.map(n);
              id = keep(stamp(g, `${i} morph ${how} ${m.side} ${!!m.flatShading} ${place(laid(m))}`), () => { const made = solid(g, group, m), p = g.attributes.position; how.forEach((k, j) => { const t = g.morphAttributes.position[j]; if (k && t) for (let v = 0; v < p.count; v++) for (let c = 0; c < 3; c++) made[0][v * 3 + c] += k * (g.morphTargetsRelative ? read(t, v, c) : read(t, v, c) - read(p, v, c)); }); made[1] = null; return made; });
            } else {
              id = keep(stamp(g, `${i} ${m.side} ${!!m.flatShading} ${!!m.vertexColors} ${place(laid(m))}`), () => solid(g, group, m));
            }
          }
          attrs["data-raw"] = id;
          if (!shade || !o.castShadow) attrs.shadow = "off";
          const alpha = m.transparent ? m.opacity : 1;
          if (o.isInstancedMesh) {
            for (let k = 0; k < o.count; k++) {
              const own = o.instanceColor ? { ...attrs, color: hex([0, 1, 2].map((c) => read(o.instanceColor, k, c) * (m.color ? rgb(m.color)[c] : 1))) } : attrs;
              thing(`${o.uuid} ${i} ${k}`, o, own, m, times(e, o.instanceMatrix.array.subarray(k * 16, k * 16 + 16)), alpha);
            }
          } else thing(`${o.uuid} ${i}`, o, attrs, m, e, alpha);
        });
      }
      for (const x of things.values()) if (x.seen !== f && x.gone === undefined) { x.gone = f; mark(x.tracks, x.tag ? "power" : "opacity", "0"); } else if (x.seen === f) delete x.gone;
      mark(world, "shadows", shade ? "on" : "off");
    },
    write() {
      const q = page.quoted, said = new Set();
      const value = (t, from) => t.length === 1 ? t[0][1] : `{@${t.map(([f, v]) => `${f} ${v}`).join("|")}}`;
      const body = [...things.values()].map((x) => {
        const a = new Map();
        for (const [k, t] of x.tracks) a.set(k, t);
        const fade = a.get(x.tag ? "power" : "opacity");
        if (x.first > (world.get("camera")?.[0][0] ?? 0)) fade.unshift([Math.max(0, x.first - 1), "0"]);
        const ids = a.get("data-raw");
        if (ids && ids.length > 1) return swapped(x, a, ids, said);
        const attrs = [...a].filter(([k]) => k !== "data-raw-skin").map(([k, t]) => k === "data-raw" ? raw(t[0][1], said) : steady(k) ? ` ${k}="${q(t[t.length - 1][1])}"` : ` ${k}="${q(value(t))}"`).join("");
        return closed(`<${x.tag ?? "mesh"} id="${q(x.id)}"${x.tag ? "" : ' shape="raw"'}${attrs}`, a, x.tag ?? "mesh");
      }).join("");
      const attrs = [...world].filter(([k, t]) => !(k === "shadows" && t[t.length - 1][1] === "on")).map(([k, t]) => ` ${k}="${q(k === "shadows" ? t[t.length - 1][1] : value(t))}"`).join("") + (told.size ? ` data-left-out="${q([...told].join("|"))}"` : "");
      return { attrs, body };
    },
  };
  const closed = (head, a, tag) => {
    const pic = a.get("data-raw-skin")?.[0][1];
    if (!pic) return `${head}/>`;
    const w = pic.width, h = pic.height;
    return `${head}><skin width="${w}" height="${h}"><svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" style="position: absolute; left: 0; top: 0"><defs>${pic.defs()}</defs>${skins.get(pic).text}</svg></skin></${tag}>`;
  };
  const steady = (k) => ["texture", "shine", "metal", "glass", "glow", "light", "shadow", "data-raw-plain"].includes(k);
  const raw = (id, said) => { const s = [...shapes.values()].find((s) => s.id === id); if (said.has(id)) return ` data-raw="${id}"`; said.add(id); return ` data-raw="${id}|${s.text}"`; };
  const swapped = (x, a, ids, said) => {
    const q = page.quoted, value = (t) => t.length === 1 ? t[0][1] : `{@${t.map(([f, v]) => `${f} ${v}`).join("|")}}`;
    return ids.map(([f, id], i) => {
      const to = ids[i + 1]?.[0], own = a.get("opacity"), at = (g) => { let v = own[0][1]; for (const [k, o] of own) if (k <= g) v = o; return v; };
      const show = [...(i ? [[0, "0"]] : []), [f, at(f)], ...own.filter(([k]) => k > f && (to === undefined || k < to)), ...(to === undefined ? [] : [[to, "0"]])];
      const attrs = [...a].filter(([k]) => k !== "data-raw-skin").map(([k, t]) => k === "data-raw" ? raw(id, said) : k === "opacity" ? ` opacity="${q(`{@${show.map(([f, v]) => `${f} ${v}`).join("|")}}`)}"` : steady(k) ? ` ${k}="${q(t[t.length - 1][1])}"` : ` ${k}="${q(value(t))}"`).join("");
      return closed(`<mesh id="${q(i ? `${x.id}_${i}` : x.id)}" shape="raw"${attrs}`, a, "mesh");
    }).join("");
  };
  canvas.scene3 = it;
  return it;
};
})();
