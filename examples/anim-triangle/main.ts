import { Canvas, gpu, GPUBufferUsage, type GPU } from "../../dist/main.mjs";
import fs from "node:fs/promises";
import path from "node:path";

interface Navigator {
  gpu: GPU;
}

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
