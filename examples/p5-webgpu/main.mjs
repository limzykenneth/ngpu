// To make this runnable:
// 1. In p5.js, run `npm run build`
// 2. From lib, copy p5.node.esm.js + p5.webgpu.esm.js into this folder

import {
  Canvas,
  gpu,
  GPUBufferUsage,
  GPUMapMode,
  GPUShaderStage,
  GPUTextureUsage,
} from "../../dist/main.mjs";

// TODO make this part of the build? pass these in? this is hacky
Object.assign(globalThis, { GPUBufferUsage, GPUMapMode, GPUShaderStage, GPUTextureUsage });
Object.defineProperty(globalThis, "navigator", { value: { gpu }, configurable: true });

const { default: p5 } = await import("./p5.node.esm.js");
const { default: webgpu } = await import("./p5.webgpu.esm.js");
p5.registerAddon(webgpu);
p5.disableWebGLFallback = true;

const canvas = new Canvas({ width: 50, height: 50 });

new p5((p) => {
  p.setup = async () => {
   try {
    await p.createCanvas(50, 50, p.WEBGPU, canvas);
    p.background("white");
    for (const [i, color] of ["red", "lime", "blue"].entries()) {
      p.push();
      p.rotate(p.TWO_PI * (i / 3));
      p.fill(color);
      p.translate(15, 0);
      p.noStroke();
      // TODO fails with "Failed to get Buffer pointer and length" from
      // device.queue.writeBuffer(buffer, 0, data.buffer, byteOffset, byteLength)
      p.circle(0, 0, 20);
      p.pop();
    }
   } catch (e) { console.error("SETUP ERROR:", e); }
  };
});
