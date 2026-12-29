import {
  OffscreenCanvas,
  gpu,
  GPUBufferUsage,
  GPUTextureUsage,
  type GPU,
  type GPURenderPassDescriptor,
} from "../../dist/main.mjs";
import fs from "node:fs/promises";
import path from "node:path";

interface Navigator {
  gpu: GPU;
}

const canvas = new OffscreenCanvas(600, 400, { autoPoll: false });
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
    usage: GPUTextureUsage.COPY_SRC | GPUTextureUsage.RENDER_ATTACHMENT,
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

  const rawBytes = await canvas.convertToBlob();
  await fs.writeFile("./img.png", rawBytes);

  function frame() {
    if (!device) return;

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
  }
}

await createWebGPU({ navigator, canvas });
