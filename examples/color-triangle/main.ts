import {
  Canvas as WebGPUCanvas,
  GPU,
  type Context,
  type GPURenderPassDescriptor,
} from "../../dist/index.js";
import fs from "node:fs/promises";
import path from "node:path";

interface Navigator {
  gpu: GPU;
}

const GPUBufferUsage = {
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

interface Dimension {
  width: number;
  height: number;
}

class Canvas {
  #webgpuCanvas: WebGPUCanvas;
  #context: Context | null = null;

  constructor(dimension?: Dimension) {
    this.#webgpuCanvas = new WebGPUCanvas(dimension);
  }

  getContext(context: string) {
    this.#context = this.#webgpuCanvas.getWebgpuContext(gpu);
    return this.#context;
  }

  poll() {
    return this.#webgpuCanvas.poll();
  }
}

const gpu = new GPU();
const canvas = new Canvas({ width: 600, height: 400 });
const navigator = { gpu } as Navigator;

async function createWebGPU({ navigator, canvas }: { navigator: Navigator; canvas: Canvas }) {
  const adapter = await navigator.gpu.requestAdapter();
  const device = await adapter?.requestDevice();
  if (!device) return;

  const presentationFormat = navigator.gpu.getPreferredCanvasFormat();

  const context = canvas.getContext("webgpu");
  context.configure({
    device,
    format: presentationFormat,
  });

  const vertices = new Float32Array([
    0.0, 0.5, 1.0, 0.25, 0.2, -0.5, -0.5, 0.2, 0.85, 0.35, 0.5, -0.5, 0.25, 0.45, 1.0,
  ]);
  const vertexBuffer = device.createBuffer({
    label: "Colored triangle vertices",
    size: vertices.byteLength,
    usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.VERTEX,
  });
  device.queue.writeBuffer(vertexBuffer, 0, vertices);

  const indices = new Uint16Array([0, 1, 2, 0, 2, 3]);
  const indexBuffer = device.createBuffer({
    size: indices.byteLength,
    usage: GPUBufferUsage.INDEX | GPUBufferUsage.COPY_DST,
  });
  device.queue.writeBuffer(indexBuffer, 0, indices);

  const shaderCode = await fs.readFile(
    path.resolve(import.meta.dirname, "../shaders/color-triangle.wgsl"),
    { encoding: "utf8" },
  );
  const pipeline = device.createRenderPipeline({
    label: "Render Pipeline",
    layout: device.createPipelineLayout({
      label: "Render Pipeline Layout",
      bindGroupLayouts: [],
    }),
    vertex: {
      module: device.createShaderModule({
        code: shaderCode,
      }),
      buffers: [
        {
          arrayStride: 5 * 4,
          attributes: [
            { shaderLocation: 0, offset: 0, format: "float32x2" },
            { shaderLocation: 1, offset: 8, format: "float32x3" },
          ],
        },
      ],
      entryPoint: "vs_main",
    },
    fragment: {
      module: device.createShaderModule({
        code: shaderCode,
      }),
      entryPoint: "fs_main",
      targets: [
        {
          format: presentationFormat,
        },
      ],
    },
    primitive: {
      topology: "triangle-list",
    },
  });

  frame();

  function frame() {
    if (!device) return;

    if (!canvas.poll()) {
      process.exit(0);
    }

    const commandEncoder = device.createCommandEncoder();
    const textureView = context.getCurrentTexture()?.createView();

    if (textureView) {
      const renderPassDescriptor: GPURenderPassDescriptor = {
        colorAttachments: [
          {
            view: textureView,
            clearValue: [0.1, 0.2, 0.3, 1.0],
            loadOp: "clear",
            storeOp: "store",
          },
        ],
      };

      const passEncoder = commandEncoder.beginRenderPass(renderPassDescriptor);
      passEncoder.setPipeline(pipeline);
      passEncoder.setVertexBuffer(0, vertexBuffer);
      passEncoder.setIndexBuffer(indexBuffer, "uint16");
      passEncoder.drawIndexed(indices.length);
      passEncoder.draw(3);
      passEncoder.end();
      device.queue.submit([commandEncoder.finish()]);
    }
    // console.log("frame end");
    setImmediate(frame);
  }
}

await createWebGPU({ navigator, canvas });
