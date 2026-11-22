import {
  Canvas as WebGPUCanvas,
  GPU,
  type Context,
  type GPURenderPassDescriptor,
} from "./dist/index.js";
import fs from "node:fs/promises";

interface Navigator {
  gpu: GPU;
}

class Canvas {
  #webgpuCanvas: WebGPUCanvas;
  #context: Context | null = null;

  constructor() {
    this.#webgpuCanvas = new WebGPUCanvas();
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
  const adapter = await navigator.gpu.requestAdapter();
  const device = await adapter?.requestDevice();
  if (!device) return;

  // const presentationFormat = navigator.gpu.getPreferredCanvasFormat();

  const context = canvas.getContext("webgpu");
  context.configure({
    device,
    // format: presentationFormat,
  });

  const shaderCode = await fs.readFile("./src/shader.wgsl", { encoding: "utf8" });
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
      entryPoint: "vs_main",
    },
    fragment: {
      module: device.createShaderModule({
        code: shaderCode,
      }),
      entryPoint: "fs_main",
      targets: [
        {
          format: "rgba8unorm",
        },
      ],
    },
    primitive: {
      topology: "triangle-list",
    },
  });

  frame();
  // canvas.run();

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
            // clearValue: [0, 0, 0, 0], // Clear to transparent
            loadOp: "clear",
            storeOp: "store",
          },
        ],
      };

      const passEncoder = commandEncoder.beginRenderPass(renderPassDescriptor);
      passEncoder.setPipeline(pipeline);
      passEncoder.draw(3);
      passEncoder.end();

      device.queue.submit([commandEncoder.finish()]);
    }
    // console.log("frame end");
    setImmediate(frame);
  }
}

await createWebGPU({ navigator, canvas });
