import { mat4 } from "wgpu-matrix";
import {
  Canvas as WebGPUCanvas,
  GPU,
  type Context,
  type GPURenderPassDescriptor,
  type GPUTexture,
} from "../../dist/index.js";
import fs from "node:fs/promises";
import path from "node:path";
import {
  cubeVertexArray,
  cubeVertexSize,
  cubeUVOffset,
  cubePositionOffset,
  cubeVertexCount,
} from "./cube";
import { PNG } from "pngjs";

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

const GPUTextureUsage = {
  COPY_SRC: 0x01,
  COPY_DST: 0x02,
  TEXTURE_BINDING: 0x04,
  STORAGE_BINDING: 0x08,
  RENDER_ATTACHMENT: 0x10,
  TRANSIENT_ATTACHMENT: 0x20,
};

interface Dimension {
  width: number;
  height: number;
}

class Canvas {
  #webgpuCanvas: WebGPUCanvas;
  #context: Context | null = null;
  width: number;
  height: number;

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
}

const gpu = new GPU();
const canvas = new Canvas({ width: 800, height: 600 });
const navigator = { gpu } as Navigator;

async function createWebGPU({ navigator, canvas }: { navigator: Navigator; canvas: Canvas }) {
  const basicVertWGSL = await fs.readFile(
    path.resolve(import.meta.dirname, "../shaders/basic.vert.wgsl"),
    { encoding: "utf8" },
  );
  const sampleTextureMixColorWGSL = await fs.readFile(
    path.resolve(import.meta.dirname, "../shaders/sampleTextureMixColor.frag.wgsl"),
    {
      encoding: "utf8",
    },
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

  // Create a vertex buffer from the cube data.
  const verticesBuffer = device.createBuffer({
    size: cubeVertexArray.byteLength,
    usage: GPUBufferUsage.VERTEX,
    mappedAtCreation: true,
  });
  new Float32Array(verticesBuffer.getMappedRange()).set(cubeVertexArray);
  verticesBuffer.unmap();

  const pipeline = device.createRenderPipeline({
    layout: "auto",
    vertex: {
      module: device.createShaderModule({
        code: basicVertWGSL,
      }),
      buffers: [
        {
          arrayStride: cubeVertexSize,
          attributes: [
            {
              // position
              shaderLocation: 0,
              offset: cubePositionOffset,
              format: "float32x4",
            },
            {
              // uv
              shaderLocation: 1,
              offset: cubeUVOffset,
              format: "float32x2",
            },
          ],
        },
      ],
    },
    fragment: {
      module: device.createShaderModule({
        code: sampleTextureMixColorWGSL,
      }),
      targets: [
        {
          format: presentationFormat,
        },
      ],
    },
    primitive: {
      topology: "triangle-list",

      // Backface culling since the cube is solid piece of geometry.
      // Faces pointing away from the camera will be occluded by faces
      // pointing toward the camera.
      cullMode: "back",
    },

    // Enable depth testing so that the fragment closest to the camera
    // is rendered in front.
    depthStencil: {
      depthWriteEnabled: true,
      depthCompare: "less",
      format: "depth24plus",
    },
  });

  const depthTexture = device.createTexture({
    size: [canvas.width, canvas.height],
    format: "depth24plus",
    usage: GPUTextureUsage.RENDER_ATTACHMENT,
  });

  const uniformBufferSize = 4 * 16; // 4x4 matrix
  const uniformBuffer = device.createBuffer({
    size: uniformBufferSize,
    usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
  });

  // Fetch the image and upload it into a GPUTexture.
  let cubeTexture: GPUTexture;
  {
    // const response = await fetch("../../assets/img/Di-3d.png");
    // const imageBitmap = await createImageBitmap(await response.blob());
    const imageData = await fs.readFile(path.resolve(import.meta.dirname, "../assets/Di-3d.png"));
    const image = PNG.sync.read(imageData);

    cubeTexture = device.createTexture({
      size: [image.width, image.height, 1],
      format: "rgba8unorm",
      usage:
        GPUTextureUsage.TEXTURE_BINDING |
        GPUTextureUsage.COPY_DST |
        GPUTextureUsage.RENDER_ATTACHMENT,
    });
    device.queue.writeTexture(
      {
        texture: cubeTexture,
      },
      image.data.buffer,
      {
        bytesPerRow: 4 * image.width,
        rowsPer_image: image.height,
      },
      {
        width: image.width,
        height: image.height,
      },
    );
    // device.queue.copyExternalImageToTexture({ source: imageBitmap }, { texture: cubeTexture }, [
    //   imageBitmap.width,
    //   imageBitmap.height,
    // ]);
  }

  // Create a sampler with linear filtering for smooth interpolation.
  const sampler = device.createSampler({
    magFilter: "linear",
    minFilter: "linear",
  });

  const uniformBindGroup = device.createBindGroup({
    layout: pipeline.getBindGroupLayout(0),
    entries: [
      { binding: 0, resource: uniformBuffer },
      { binding: 1, resource: sampler },
      { binding: 2, resource: cubeTexture.createView() },
    ],
  });

  const renderPassDescriptor: GPURenderPassDescriptor = {
    colorAttachments: [
      {
        view: undefined, // Assigned later
        clearValue: [0.5, 0.5, 0.5, 1.0],
        loadOp: "clear",
        storeOp: "store",
      },
    ],
    depthStencilAttachment: {
      view: depthTexture.createView(),
      depthClearValue: 1.0,
      depthLoadOp: "clear",
      depthStoreOp: "store",
    },
  };

  const aspect = canvas.width / canvas.height;
  const projectionMatrix = mat4.perspective((2 * Math.PI) / 5, aspect, 1, 100.0);
  const modelViewProjectionMatrix = mat4.create();

  function getTransformationMatrix() {
    const viewMatrix = mat4.identity();
    mat4.translate(viewMatrix, [0, 0, -4], viewMatrix);
    const now = Date.now() / 1000;
    mat4.rotate(viewMatrix, [Math.sin(now), Math.cos(now), 0], 1, viewMatrix);

    mat4.multiply(projectionMatrix, viewMatrix, modelViewProjectionMatrix);

    return modelViewProjectionMatrix;
  }

  function frame() {
    if (!device) return;

    if (!canvas.poll()) {
      process.exit(0);
    }

    const transformationMatrix = getTransformationMatrix();
    device.queue.writeBuffer(
      uniformBuffer,
      0,
      transformationMatrix,
      transformationMatrix.byteOffset,
      transformationMatrix.byteLength,
    );
    renderPassDescriptor.colorAttachments[0].view = context.getCurrentTexture().createView();

    const commandEncoder = device.createCommandEncoder();
    const passEncoder = commandEncoder.beginRenderPass(renderPassDescriptor);
    passEncoder.setPipeline(pipeline);
    passEncoder.setBindGroup(0, uniformBindGroup);
    passEncoder.setVertexBuffer(0, verticesBuffer);
    passEncoder.draw(cubeVertexCount);
    passEncoder.end();
    device.queue.submit([commandEncoder.finish()]);

    // console.log("frame end");
    setImmediate(frame);
  }

  setImmediate(frame);
}

await createWebGPU({ navigator, canvas });
