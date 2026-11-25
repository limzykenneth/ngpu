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
const canvas = new Canvas();
const navigator = { gpu } as Navigator;

async function createWebGPU({ navigator, canvas }: { navigator: Navigator; canvas: Canvas }) {
  const shaderCode = await fs.readFile(
    path.resolve(import.meta.dirname, "../shaders/anim-triangle.wgsl"),
    { encoding: "utf8" },
  );

  const adapter = await navigator.gpu.requestAdapter();
  const device = await adapter?.requestDevice();
  if (!device) return;

  const presentationFormat = navigator.gpu.getPreferredCanvasFormat();

  const context = canvas.getContext("webgpu");
  context.configure({
    device,
    format: presentationFormat,
  });

  const colorData = new Float32Array(4);
  const scaleData = new Float32Array(4);

  const colorBuffer = device.createBuffer({
    label: "Bind group color",
    size: colorData.byteLength,
    usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
  });
  const scaleBuffer = device.createBuffer({
    label: "Bind group scale",
    size: scaleData.byteLength,
    usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
  });

  const module = device.createShaderModule({ label: "Bind group shader", code: shaderCode });
  const pipeline = device.createRenderPipeline({
    label: "Bind group pipeline",
    layout: "auto",
    vertex: { module, entryPoint: "vs_main" },
    fragment: {
      module,
      entryPoint: "fs_main",
      targets: [{ format: presentationFormat }],
    },
    primitive: { topology: "triangle-list" },
  });

  const bindGroup = device.createBindGroup({
    label: "Color and scale",
    layout: pipeline.getBindGroupLayout(0),
    entries: [
      { binding: 0, resource: { buffer: colorBuffer } },
      { binding: 1, resource: { buffer: scaleBuffer } },
    ],
  });

  const startedAt = performance.now();
  const frame = () => {
    if (!canvas.poll()) {
      process.exit(0);
    }
    draw((performance.now() - startedAt) / 1000);
    setImmediate(frame);
  };
  setImmediate(frame);

  function draw(time: number) {
    if (!device) return;

    colorData[0] = 0.95;
    colorData[1] = 0.35 + 0.25 * Math.sin(time);
    colorData[2] = 0.2;
    colorData[3] = 1;
    scaleData[0] = 0.45 + 0.4 * (0.5 + 0.5 * Math.sin(time * 1.4));
    device.queue.writeBuffer(colorBuffer, 0, colorData);
    device.queue.writeBuffer(scaleBuffer, 0, scaleData);

    const encoder = device.createCommandEncoder();
    const pass = encoder.beginRenderPass({
      colorAttachments: [
        {
          view: context.getCurrentTexture().createView(),
          clearValue: { r: 0.3, g: 0.3, b: 0.3, a: 1 },
          loadOp: "clear",
          storeOp: "store",
        },
      ],
    });
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, bindGroup);
    pass.draw(3);
    pass.end();
    device.queue.submit([encoder.finish()]);

    // console.log("frame end");
    // setImmediate(frame);
  }

  // setImmediate(frame);
}

await createWebGPU({ navigator, canvas });
