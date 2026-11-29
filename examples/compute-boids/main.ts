import {
  Canvas,
  gpu,
  GPUBufferUsage,
  GPUMapMode,
  type GPU,
  type GPURenderPassDescriptor,
  type GPUComputePassDescriptor,
  type GPUQuerySet,
  type GPUBuffer,
  type GPUBindGroup,
} from "../../dist/main.mjs";
import fs from "node:fs/promises";
import path from "node:path";

interface Navigator {
  gpu: GPU;
}

const canvas = new Canvas({ width: 800, height: 600 });
const navigator = { gpu } as Navigator;

async function createWebGPU({ navigator, canvas }: { navigator: Navigator; canvas: Canvas }) {
  const spriteWGSL = await fs.readFile(
    path.resolve(import.meta.dirname, "../shaders/sprite.wgsl"),
    { encoding: "utf8" },
  );
  const updateSpritesWGSL = await fs.readFile(
    path.resolve(import.meta.dirname, "../shaders/updateSprites.wgsl"),
    {
      encoding: "utf8",
    },
  );

  const adapter = await navigator.gpu.requestAdapter();
  const hasTimestampQuery = adapter.features.has("timestamp-query");
  const device = await adapter.requestDevice({
    requiredFeatures: hasTimestampQuery ? ["timestamp-query"] : [],
  });
  if (!device) return;

  const presentationFormat = navigator.gpu.getPreferredCanvasFormat();

  const context = canvas.getContext("webgpu");
  context.configure({
    device,
    format: presentationFormat,
  });

  const spriteShaderModule = device.createShaderModule({ code: spriteWGSL });

  const renderPipeline = device.createRenderPipeline({
    layout: "auto",
    vertex: {
      module: spriteShaderModule,
      buffers: [
        {
          // instanced particles buffer
          arrayStride: 4 * 4,
          stepMode: "instance",
          attributes: [
            {
              // instance position
              shaderLocation: 0,
              offset: 0,
              format: "float32x2",
            },
            {
              // instance velocity
              shaderLocation: 1,
              offset: 2 * 4,
              format: "float32x2",
            },
          ],
        },
        {
          // vertex buffer
          arrayStride: 2 * 4,
          stepMode: "vertex",
          attributes: [
            {
              // vertex positions
              shaderLocation: 2,
              offset: 0,
              format: "float32x2",
            },
          ],
        },
      ],
    },
    fragment: {
      module: spriteShaderModule,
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

  const computePipeline = device.createComputePipeline({
    layout: "auto",
    compute: {
      module: device.createShaderModule({
        code: updateSpritesWGSL,
      }),
    },
  });

  const renderPassDescriptor: GPURenderPassDescriptor = {
    colorAttachments: [
      {
        view: undefined, // Assigned later
        clearValue: [0, 0, 0, 1],
        loadOp: "clear" as const,
        storeOp: "store" as const,
      },
    ],
  };

  const computePassDescriptor: GPUComputePassDescriptor = {};

  /** Storage for timestamp query results */
  let querySet: GPUQuerySet | undefined = undefined;
  /** Timestamps are resolved into this buffer */
  let resolveBuffer: GPUBuffer | undefined = undefined;
  /** Pool of spare buffers for MAP_READing the timestamps back to CPU. A buffer
   * is taken from the pool (if available) when a readback is needed, and placed
   * back into the pool once the readback is done and it's unmapped. */
  const spareResultBuffers = [];

  if (hasTimestampQuery) {
    querySet = device.createQuerySet({
      type: "timestamp",
      count: 4,
    });
    resolveBuffer = device.createBuffer({
      size: 4 * BigInt64Array.BYTES_PER_ELEMENT,
      usage: GPUBufferUsage.QUERY_RESOLVE | GPUBufferUsage.COPY_SRC,
    });
    computePassDescriptor.timestampWrites = {
      querySet,
      beginningOfPassWriteIndex: 0,
      endOfPassWriteIndex: 1,
    };
    renderPassDescriptor.timestampWrites = {
      querySet,
      beginningOfPassWriteIndex: 2,
      endOfPassWriteIndex: 3,
    };
  }

  // prettier-ignore
  const vertexBufferData = new Float32Array([
    -0.01, -0.02, 0.01,
    -0.02, 0.0, 0.02,
  ]);

  const spriteVertexBuffer = device.createBuffer({
    size: vertexBufferData.byteLength,
    usage: GPUBufferUsage.VERTEX,
    mappedAtCreation: true,
  });
  new Float32Array(spriteVertexBuffer.getMappedRange()).set(vertexBufferData);
  spriteVertexBuffer.unmap();

  const simParams = {
    deltaT: 0.04,
    rule1Distance: 0.1,
    rule2Distance: 0.025,
    rule3Distance: 0.025,
    rule1Scale: 0.02,
    rule2Scale: 0.05,
    rule3Scale: 0.005,
  };

  const simParamBufferSize = 7 * Float32Array.BYTES_PER_ELEMENT;
  const simParamBuffer = device.createBuffer({
    size: simParamBufferSize,
    usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
  });

  function updateSimParams() {
    device.queue.writeBuffer(
      simParamBuffer,
      0,
      new Float32Array([
        simParams.deltaT,
        simParams.rule1Distance,
        simParams.rule2Distance,
        simParams.rule3Distance,
        simParams.rule1Scale,
        simParams.rule2Scale,
        simParams.rule3Scale,
      ]),
    );
  }

  updateSimParams();

  const numParticles = 1500;
  const initialParticleData = new Float32Array(numParticles * 4);
  for (let i = 0; i < numParticles; ++i) {
    initialParticleData[4 * i + 0] = 2 * (Math.random() - 0.5);
    initialParticleData[4 * i + 1] = 2 * (Math.random() - 0.5);
    initialParticleData[4 * i + 2] = 2 * (Math.random() - 0.5) * 0.1;
    initialParticleData[4 * i + 3] = 2 * (Math.random() - 0.5) * 0.1;
  }

  const particleBuffers: GPUBuffer[] = new Array(2);
  const particleBindGroups: GPUBindGroup[] = new Array(2);
  for (let i = 0; i < 2; ++i) {
    particleBuffers[i] = device.createBuffer({
      size: initialParticleData.byteLength,
      usage: GPUBufferUsage.VERTEX | GPUBufferUsage.STORAGE,
      mappedAtCreation: true,
    });
    new Float32Array(particleBuffers[i].getMappedRange()).set(initialParticleData);
    particleBuffers[i].unmap();
  }

  for (let i = 0; i < 2; ++i) {
    particleBindGroups[i] = device.createBindGroup({
      layout: computePipeline.getBindGroupLayout(0),
      entries: [
        { binding: 0, resource: simParamBuffer },
        { binding: 1, resource: particleBuffers[i] },
        { binding: 2, resource: particleBuffers[(i + 1) % 2] },
      ],
    });
  }

  let t = 0;
  let computePassDurationSum = 0;
  let renderPassDurationSum = 0;
  let timerSamples = 0;

  function frame() {
    if (!device) return;

    if (!canvas.poll()) {
      process.exit(0);
    }

    renderPassDescriptor.colorAttachments[0].view = context.getCurrentTexture().createView();

    const commandEncoder = device.createCommandEncoder();
    {
      const passEncoder = commandEncoder.beginComputePass(computePassDescriptor);
      passEncoder.setPipeline(computePipeline);
      passEncoder.setBindGroup(0, particleBindGroups[t % 2]);
      passEncoder.dispatchWorkgroups(Math.ceil(numParticles / 64));
      passEncoder.end();
    }
    {
      const passEncoder = commandEncoder.beginRenderPass(renderPassDescriptor);
      passEncoder.setPipeline(renderPipeline);
      passEncoder.setVertexBuffer(0, particleBuffers[(t + 1) % 2]);
      passEncoder.setVertexBuffer(1, spriteVertexBuffer);
      passEncoder.draw(3, numParticles, 0, 0);
      passEncoder.end();
    }

    let resultBuffer: GPUBuffer;
    if (hasTimestampQuery) {
      resultBuffer =
        spareResultBuffers.pop() ||
        device.createBuffer({
          size: 4 * BigInt64Array.BYTES_PER_ELEMENT,
          usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ,
        });
      commandEncoder.resolveQuerySet(querySet, 0, 4, resolveBuffer, 0);
      commandEncoder.copyBufferToBuffer(resolveBuffer, resultBuffer);
    }

    device.queue.submit([commandEncoder.finish()]);

    //     if (hasTimestampQuery) {
    //       resultBuffer.mapAsync(GPUMapMode.READ).then(() => {
    //         const times = new BigInt64Array(resultBuffer.getMappedRange());
    //         const computePassDuration = Number(times[1] - times[0]);
    //         const renderPassDuration = Number(times[3] - times[2]);
    //
    //         // In some cases the timestamps may wrap around and produce a negative
    //         // number as the GPU resets it's timings. These can safely be ignored.
    //         if (computePassDuration > 0 && renderPassDuration > 0) {
    //           computePassDurationSum += computePassDuration;
    //           renderPassDurationSum += renderPassDuration;
    //           timerSamples++;
    //         }
    //         resultBuffer.unmap();
    //
    //         // Periodically update the text for the timer stats
    //         const kNumTimerSamplesPerUpdate = 100;
    //         if (timerSamples >= kNumTimerSamplesPerUpdate) {
    //           const avgComputeMicroseconds = Math.round(computePassDurationSum / timerSamples / 1000);
    //           const avgRenderMicroseconds = Math.round(renderPassDurationSum / timerSamples / 1000);
    //           computePassDurationSum = 0;
    //           renderPassDurationSum = 0;
    //           timerSamples = 0;
    //         }
    //         spareResultBuffers.push(resultBuffer);
    //       });
    //     }

    ++t;

    // console.log("frame end");
    setImmediate(frame);
  }

  setImmediate(frame);
}

await createWebGPU({ navigator, canvas });
