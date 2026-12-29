import {
  GPU,
  Canvas as WebGPUCanvas,
  OffscreenCanvas as WebGPUOffscreenCanvas,
  type Context,
} from "./build/index.js";

export * from "./build/index.js";

export const GPUBufferUsage = {
  MAP_READ: 1,
  MAP_WRITE: 2,
  COPY_SRC: 4,
  COPY_DST: 8,
  INDEX: 16,
  VERTEX: 32,
  UNIFORM: 64,
  STORAGE: 128,
  INDIRECT: 256,
  QUERY_RESOLVE: 512,
};

export const GPUTextureUsage = {
  COPY_SRC: 0x01,
  COPY_DST: 0x02,
  TEXTURE_BINDING: 0x04,
  STORAGE_BINDING: 0x08,
  RENDER_ATTACHMENT: 0x10,
  TRANSIENT_ATTACHMENT: 0x20,
};

export const GPUShaderStage = {
  VERTEX: 0x1,
  FRAGMENT: 0x2,
  COMPUTE: 0x4,
};

export const GPUMapMode = {
  READ: 0x01,
  WRITE: 0x02,
};

interface Dimension {
  width: number;
  height: number;
}

export const gpu = new GPU();

export class Canvas {
  #webgpuCanvas: WebGPUCanvas;
  #context: Context | null = null;
  width: number;
  height: number;
  readonly isP5WGPUCanvas = true;

  constructor(dimension?: Dimension) {
    this.#webgpuCanvas = new WebGPUCanvas(dimension);
    // TODO: get width and height info from Rust
    this.width = dimension?.width ?? 800;
    this.height = dimension?.height ?? 600;
  }

  getContext(context: string) {
    this.#context = this.#webgpuCanvas.getWebgpuContext(gpu);
    return this.#context;
  }

  poll() {
    return this.#webgpuCanvas.poll();
  }

  addEventListener(type: string, callback: () => void) {
    this.#webgpuCanvas.addEventListener(type, callback);
  }

  getBoundingClientRect() {
    return {
      x: 0,
      y: 0,
      width: this.width,
      height: this.height,
      top: 0,
      left: 0,
      right: this.width,
      bottom: this.height,
    };
  }
}

interface OffscreenCanvasOptions {
  autoPoll: boolean;
}

export class OffscreenCanvas {
  #webgpuCanvas: WebGPUOffscreenCanvas;
  #context: Context | null = null;
  #autoPoll: boolean;
  width: number;
  height: number;
  readonly isP5WGPUCanvas = true;

  constructor(width: number, height: number, options: OffscreenCanvasOptions = { autoPoll: true }) {
    this.#webgpuCanvas = new WebGPUOffscreenCanvas({
      width,
      height,
    });
    // TODO: get width and height info from Rust
    this.width = width ?? 800;
    this.height = height ?? 600;
    this.#autoPoll = options.autoPoll;
    if (this.#autoPoll) {
      this.poll();
    }
  }

  getContext(context: string) {
    this.#context = this.#webgpuCanvas.getWebgpuContext();
    return this.#context;
  }

  poll() {
    const result = gpu.pollAll(true);
    if (this.#autoPoll) {
      setImmediate(this.poll.bind(this));
    }
    return result;
  }

  addEventListener(type: string, callback: () => void) {
    // this.#webgpuCanvas.addEventListener(type, callback);
  }

  async convertToBlob() {
    return this.#webgpuCanvas.convertToBlob();
  }

  getBoundingClientRect() {
    return {
      x: 0,
      y: 0,
      width: this.width,
      height: this.height,
      top: 0,
      left: 0,
      right: this.width,
      bottom: this.height,
    };
  }
}
