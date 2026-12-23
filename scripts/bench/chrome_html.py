"""HTML/JS WebGL2 + WebCodecs + V8 workload served to headless Chrome."""

CHROME_HTML = """<!doctype html>
<html><head><meta charset="utf-8"></head><body>
<canvas id="c" width="1280" height="720"></canvas>
<script>
async function run() {
  const canvas = document.getElementById("c");
  const gl = canvas.getContext("webgl2", {antialias: false, powerPreference: "high-performance"});
  let vendor = "none", renderer = "none";
  if (gl) {
    const ext = gl.getExtension("WEBGL_debug_renderer_info");
    vendor = ext ? gl.getParameter(ext.UNMASKED_VENDOR_WEBGL) : gl.getParameter(gl.VENDOR);
    renderer = ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER);
  }

  let h264Hw = false, vp9Hw = false;
  if (typeof VideoDecoder !== "undefined") {
    try {
      const r1 = await VideoDecoder.isConfigSupported({
        codec: "avc1.640028", codedWidth: 1920, codedHeight: 1080, hardwareAcceleration: "prefer-hardware"
      });
      h264Hw = !!r1.supported;
      const r2 = await VideoDecoder.isConfigSupported({
        codec: "vp09.00.10.08", codedWidth: 1920, codedHeight: 1080, hardwareAcceleration: "prefer-hardware"
      });
      vp9Hw = !!r2.supported;
    } catch (e) {}
  }

  const vsSrc = `#version 300 es
  in vec2 p;
  void main() { gl_Position = vec4(p, 0.0, 1.0); }`;
  const fsSrc = `#version 300 es
  precision highp float;
  uniform float u_t;
  out vec4 o;
  void main() {
    vec2 uv = gl_FragCoord.xy / vec2(1280.0, 720.0);
    float acc = 0.0;
    for (int i = 0; i < 240; i++) {
      float fi = float(i);
      acc += sin(uv.x * (12.0 + fi * 0.3) + u_t) * cos(uv.y * (10.0 + fi * 0.25) - u_t * 0.7);
      acc = fract(acc * 1.13 + 0.07 * fi);
    }
    o = vec4(acc, fract(acc * 2.1), fract(acc * 3.7), 1.0);
  }`;

  function compile(type, src) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    return s;
  }
  const prog = gl.createProgram();
  gl.attachShader(prog, compile(gl.VERTEX_SHADER, vsSrc));
  gl.attachShader(prog, compile(gl.FRAGMENT_SHADER, fsSrc));
  gl.linkProgram(prog);
  gl.useProgram(prog);

  const buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1,-1, 1,-1, -1,1, 1,1]), gl.STATIC_DRAW);
  const loc = gl.getAttribLocation(prog, "p");
  gl.enableVertexAttribArray(loc);
  gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
  const uT = gl.getUniformLocation(prog, "u_t");

  const dts = [];
  const px = new Uint8Array(4);
  const totalFrames = 135;
  const warmup = 15;
  for (let i = 0; i < totalFrames; i++) {
    const t0 = performance.now();
    gl.uniform1f(uT, i * 0.05);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
    const dt = performance.now() - t0;
    if (i >= warmup) dts.push(dt);
    if (i % 10 === 9) await new Promise(r => setTimeout(r, 0));
  }

  const jt0 = performance.now();
  let sum = 0.0;
  for (let i = 1; i <= 2500000; i++) {
    sum += Math.sqrt(i) * Math.sin(i * 0.001);
  }
  const jsMs = performance.now() - jt0;

  await fetch("/result", {
    method: "POST",
    headers: {"Content-Type": "application/json"},
    body: JSON.stringify({vendor, renderer, h264Hw, vp9Hw, dts, jsMs, sumCheck: Math.round(sum)})
  });
}
run();
</script></body></html>
"""
