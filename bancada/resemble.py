"""Resemble Enhance (MIT) carregado sem o deepspeed, só para a bancada."""
import sys, types
import numpy as np


def carrega():
    import torch
    for m in ("deepspeed", "deepspeed.accelerator", "deepspeed.runtime", "deepspeed.runtime.engine", "deepspeed.runtime.utils"):
        x = types.ModuleType(m); x.__dict__.setdefault("DeepSpeedConfig", object); x.DeepSpeedEngine = object
        x.get_accelerator = lambda: None; x.clip_grad_norm_ = None
        sys.modules[m] = x
    from huggingface_hub import snapshot_download
    from pathlib import Path
    from resemble_enhance.enhancer import inference as I
    d = Path(snapshot_download("ResembleAI/resemble-enhance"))
    run = next(d.rglob("enhancer_stage2"))
    torch.set_num_threads(4)
    def f(x):
        y, sr = I.enhance(torch.from_numpy(np.asarray(x, np.float32)), 48000, "cpu", nfe=32, solver="midpoint", lambd=0.5, tau=0.5, run_dir=run)
        from scipy.signal import resample_poly
        return resample_poly(y.cpu().numpy(), 160, 147).astype(np.float32) if sr == 44100 else y.numpy()
    return f
