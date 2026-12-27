"""Makes the picture-reading model the app uses (tearsheet-model-1.bin) from OpenCLIP's published weights.
  python3 tools/model.py vit_b_16_plus_240-laion400m_e32-699c4b84.pt OUT.bin
Weights: https://github.com/mlfoundations/open_clip/releases (MIT). Needs torch, numpy and open-clip-torch (for its word list).
Every matrix is kept in 8 bits, with one scale per row of its result; the small rest stays in 32 bits."""
import sys, json, gzip, struct, os, numpy as np, torch, open_clip
src, out = sys.argv[1:3]
want = "699c4b84"
import hashlib
assert hashlib.sha256(open(src, "rb").read()).hexdigest().startswith(want), "not the published file"
sd = torch.load(src, map_location="cpu", weights_only=False)
sd = sd.get("state_dict", sd) if isinstance(sd, dict) else sd.state_dict()
sd = {k.removeprefix("module."): v.float().numpy() for k, v in sd.items()}
table, blob = {}, bytearray()
def pad():
    while len(blob) % 64: blob.append(0)
def full(name, a):
    pad(); table[name] = {"at": len(blob), "shape": list(a.shape), "kind": "f32"}; blob.extend(np.ascontiguousarray(a, "<f4").tobytes())
def small(name, a):
    "rows x cols, one scale for each row"
    s = np.maximum(np.abs(a).max(1), 1e-9) / 127
    q = np.clip(np.rint(a / s[:, None]), -127, 127).astype("i1")
    pad(); table[name] = {"at": len(blob), "shape": list(a.shape), "kind": "i8"}; blob.extend(s.astype("<f4").tobytes()); pad(); table[name]["data"] = len(blob); blob.extend(q.tobytes())
def tower(pre, new, layers):
    for i in range(layers):
        p, n = f"{pre}transformer.resblocks.{i}.", f"{new}.{i}."
        for k, m in [("attn.in_proj_weight", "qkv"), ("attn.out_proj.weight", "out"), ("mlp.c_fc.weight", "up"), ("mlp.c_proj.weight", "down")]: small(n + m, sd[p + k])
        for k, m in [("attn.in_proj_bias", "qkv.b"), ("attn.out_proj.bias", "out.b"), ("mlp.c_fc.bias", "up.b"), ("mlp.c_proj.bias", "down.b"), ("ln_1.weight", "n1"), ("ln_1.bias", "n1.b"), ("ln_2.weight", "n2"), ("ln_2.bias", "n2.b")]: full(n + m, sd[p + k])
count = lambda pre: 1 + max(int(k.split("resblocks.")[1].split(".")[0]) for k in sd if k.startswith(pre + "transformer.resblocks."))
# Words first: they are needed for every search, and stay close together in the file.
nt, nv = count(""), count("visual.")
small("t.words", sd["token_embedding.weight"]); full("t.place", sd["positional_embedding"]); tower("", "t", nt)
full("t.norm", sd["ln_final.weight"]); full("t.norm.b", sd["ln_final.bias"]); full("t.proj", sd["text_projection"].T)
c = sd["visual.conv1.weight"]; width, patch = c.shape[0], c.shape[2]
small("v.patch", c.reshape(width, -1)); full("v.class", sd["visual.class_embedding"]); full("v.place", sd["visual.positional_embedding"])
full("v.pre", sd["visual.ln_pre.weight"]); full("v.pre.b", sd["visual.ln_pre.bias"]); tower("visual.", "v", nv)
full("v.norm", sd["visual.ln_post.weight"]); full("v.norm.b", sd["visual.ln_post.bias"]); full("v.proj", sd["visual.proj"].T)
merges = gzip.open(os.path.join(os.path.dirname(open_clip.__file__), "bpe_simple_vocab_16e6.txt.gz")).read().decode().split("\n")[1:49152 - 256 - 2 + 1]
pad(); m = "\n".join(merges).encode(); table["merges"] = {"at": len(blob), "shape": [len(m)], "kind": "text"}; blob.extend(m)
side = int(round((sd["visual.positional_embedding"].shape[0] - 1) ** 0.5)) * patch
head = json.dumps({"format": "tearsheet-model", "version": 1, "name": "OpenCLIP ViT-B-16-plus-240, LAION-400M", "side": side, "patch": patch, "width": width, "layers": nv, "heads": width // 64,
    "text_width": sd["positional_embedding"].shape[1], "text_layers": nt, "text_heads": sd["positional_embedding"].shape[1] // 64, "dims": sd["text_projection"].shape[1], "scale": float(np.exp(sd["logit_scale"])),
    "mean": [0.48145466, 0.4578275, 0.40821073], "std": [0.26862954, 0.26130258, 0.27577711], "tensors": table}).encode()
head += b" " * (-(len(head) + 16) % 64)
with open(out, "wb") as f: f.write(b"TEARMODL" + struct.pack("<II", 1, len(head)) + head + blob)
print(os.path.getsize(out), "bytes", nt, nv, side, width)
