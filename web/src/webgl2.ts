// Typed bridge to the canvas GL API (HTMLCanvasElement.getContext).
// Chromium exposes context types "2d" and "webgl2" with an OpenGL-style
// interface; these types document the surface this app uses.

export interface WebGLUniformLocation { loc: number }
export interface WebGLShader { _t: "shader" }
export interface WebGLProgram { _t: "program" }
export interface WebGLBuffer { _t: "buffer" }
export interface WebGLFramebuffer { _t: "framebuffer" }
export interface WebGLTexture { _t: "texture" }

export interface WebGL2RenderingContext {
  // lifecycle
  createProgram(): WebGLProgram | null;
  attachShader(prog: WebGLProgram, shader: WebGLShader): void;
  linkProgram(prog: WebGLProgram): void;
  useProgram(prog: WebGLProgram): void;
  getProgramParameter(prog: WebGLProgram, name: number): number | boolean | null;
  getProgramInfoLog(prog: WebGLProgram): string | null;
  createShader(type: number): WebGLShader | null;
  shaderSource(shader: WebGLShader, source: string): void;
  compileShader(shader: WebGLShader): void;
  getShaderParameter(shader: WebGLShader, name: number): number | boolean | null;
  getShaderInfoLog(shader: WebGLShader): string | null;

  // buffers / geometry
  createBuffer(): WebGLBuffer | null;
  bindBuffer(target: number, buf: WebGLBuffer | null): void;
  bufferData(target: number, data: ArrayBuffer | null, usage: number): void;
  readPixels(target: number, x: number, y: number, width: number, height: number,
    format: number, type: number, pixels: ArrayBufferView | null): void;
  getError(): number;
  getErrorString?(): string;
  vertexAttribPointer(index: number, size: number, type: number, normalized: boolean, stride: number, offset: number): void;
  enableVertexAttribArray(index: number): void;
  drawArrays(mode: number, first: number, count: number): void;

  // viewport / state
  viewport(x: number, y: number, width: number, height: number): void;
  enable(target: number): void;
  disable(target: number): void;

  // textures / framebuffers
  createTexture(): WebGLTexture | null;
  bindTexture(target: number, tex: WebGLTexture | null): void;
  texImage2D(target: number, level: number, internalformat: number, width: number,
    height: number, border: number, format: number, type: number, data: ArrayBuffer | null): void;
  texParameteri(target: number, name: number, value: number): void;
  activeTexture(target: number): void;
  createFramebuffer(): WebGLFramebuffer | null;
  bindFramebuffer(target: number, fb: WebGLFramebuffer | null): void;
  framebufferTexture2D(target: number, attachment: number, textarget: number,
    tex: WebGLTexture | null, level: number): void;

  // uniforms
  getUniformLocation(prog: WebGLProgram, name: string): WebGLUniformLocation | null;
  uniform1f(loc: WebGLUniformLocation | null, x: number): void;
  uniform2f(loc: WebGLUniformLocation | null, x: number, y: number): void;
  uniform3f(loc: WebGLUniformLocation | null, x: number, y: number, z: number): void;
  uniform1i(loc: WebGLUniformLocation | null, x: number): void;
  uniformMatrix3fv(loc: WebGLUniformLocation | null, transpose: boolean, value: Float32Array): void;
  uniform4fv(loc: WebGLUniformLocation | null, value: Float32Array): void;

  // constants
  readonly VERTEX_SHADER: number;
  readonly FRAGMENT_SHADER: number;
  readonly COMPILE_STATUS: number;
  readonly LINK_STATUS: number;
  readonly ARRAY_BUFFER: number;
  readonly STATIC_DRAW: number;
  readonly TEXTURE_2D: number;
  readonly FRAMEBUFFER: number;
  readonly COLOR_ATTACHMENT0: number;
  readonly RGBA: number;
  readonly UNSIGNED_BYTE: number;
  readonly TEXTURE_MIN_FILTER: number;
  readonly TEXTURE_MAG_FILTER: number;
  readonly LINEAR: number;
  readonly TEXTURE_WRAP_S: number;
  readonly TEXTURE_WRAP_T: number;
  readonly CLAMP_TO_EDGE: number;
  readonly BLEND: number;
  readonly FLOAT: number;
  readonly TRIANGLES: number;
  readonly TEXTURE0: number;
}

export function canvasCtx(cv: HTMLCanvasElement, type: string): CanvasRenderingContext2D | null {
  const c = cv.getContext(type);
  return c == null ? null : (c as CanvasRenderingContext2D);
}

export function webgl2(cv: HTMLCanvasElement): WebGL2RenderingContext | null {
	const c = cv.getContext("webgl2");
	return c == null ? null : (c as unknown as WebGL2RenderingContext);
}

declare global {
	interface HTMLCanvasElement {
		getContext(type: string): unknown;
	}
}