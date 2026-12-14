# Model provenance and separate licenses

Doppel's stage-0 benchmark is a noncommercial research experiment using synthetic faces. Do not redistribute weights, use them commercially, or process identifiable people without their consent. The repository contains original application code under MIT, not the model binaries. The MIT license for Doppel does not relicense third-party software or model weights.

| Component | Origin / distribution | Terms |
| --- | --- | --- |
| YuNet | OpenCV Zoo, Git LFS commit `f12e12798e8314f7c074a6656816c048dcc95b7a` | MIT model-directory license; official `face_detection_yunet_2023mar.onnx`, not the differently exported FaceFusion graph |
| ArcFace | InsightFace w600k R50, FaceFusion models-3.0.0 | InsightFace pretrained weights: noncommercial research only; independent licensing may be needed for other use |
| GHOST 1 | ai-forever/ghost, FaceFusion models-3.0.0 ONNX conversion | Apache 2.0 as reported by upstream and distributor; ArcFace terms still apply to the bundle |
| SimSwap 256 | neuralchen/SimSwap, FaceFusion models-3.0.0 ONNX conversion | Noncommercial only, original project CC BY-NC 4.0; ArcFace terms still apply |
| GFPGAN 1.4 (optional) | TencentARC, FaceFusion ONNX conversion models-3.0.0 | Apache 2.0 upstream; see [upstream terms](https://github.com/TencentARC/GFPGAN) and distribution terms; never bundled or forced |
| CrossFace converters | FaceFusion models-3.4.0 | OpenRAIL-M, subject to applicable use restrictions |

Sources: [OpenCV YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet), [InsightFace model licensing](https://github.com/deepinsight/insightface), [GHOST](https://github.com/ai-forever/ghost), [SimSwap](https://github.com/neuralchen/SimSwap), [FaceFusion model terms](https://docs.facefusion.io/introduction/licenses), [versioned release assets](https://github.com/facefusion/facefusion-assets/releases).

Synthetic test portraits are sourced from Wikimedia Commons: [Man 2.jpg](https://commons.wikimedia.org/wiki/File:Man_2.jpg) (Owlsmcgee, StyleGAN, PD-algorithm), [John Wealthington.png](https://commons.wikimedia.org/wiki/File:John_Wealthington.png) (AI / Benjamin Roll, CC BY-SA 4.0, StyleGAN, cropped/resized for benchmarking). Test images and edited outputs are stored locally, not in Git.
