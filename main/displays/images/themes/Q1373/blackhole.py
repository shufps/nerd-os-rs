"""A Schwarzschild black hole with a thin accretion disk, ray traced (numpy).
Units: Schwarzschild radius = 1, so the shadow has a radius of 2.6."""
import numpy as np

RAMP = np.array([  # disk colour over intensity
    [0.00, 0.02, 0.00, 0.06], [0.15, 0.20, 0.02, 0.32], [0.35, 0.62, 0.05, 0.42],
    [0.55, 0.98, 0.30, 0.12], [0.75, 1.00, 0.62, 0.16], [0.90, 1.00, 0.86, 0.50],
    [1.00, 1.00, 0.98, 0.90]])

def ramp(t):
    t = np.clip(t, 0, 1)
    return np.stack([np.interp(t, RAMP[:, 0], RAMP[:, i]) for i in (1, 2, 3)], -1)

def streaks(r, phi, seed):
    rng = np.random.default_rng(seed)
    s = np.zeros_like(r)
    for k in range(26):
        m = rng.integers(1, 7)
        s += np.sin(m * (phi + 5.5 / np.sqrt(r)) + r * rng.uniform(3, 17) + rng.uniform(0, 6.3)) / 26 ** .5
    return s

def render(w, h, cx, cy, shadow, incl=77, roll=-12, rin=3.0, rout=9.5, ss=3, seed=4, gain=1.0):
    """rgb (premultiplied light) and coverage of the shadow/disk, (h, w, 4)."""
    W, H = w * ss, h * ss
    y, x = np.mgrid[0:H, 0:W].astype(np.float32)
    s = 2.6 / shadow / ss
    x, y = (x - cx * ss) * s, (cy * ss - y) * s
    a = np.radians(roll); x, y = x * np.cos(a) - y * np.sin(a), x * np.sin(a) + y * np.cos(a)
    i = np.radians(incl)
    D = 40.0
    # camera in the x=0 plane, `incl` from the disk's axis (z); parallel rays
    f = np.array([0, np.sin(i), -np.cos(i)]); up = np.array([0, np.cos(i), np.sin(i)])
    p = np.stack([x, y * up[1] - D * f[1], y * up[2] - D * f[2]], -1).astype(np.float32)
    v = np.broadcast_to(f, p.shape).astype(np.float32).copy()
    h2 = np.sum(np.cross(p, v) ** 2, -1)
    col = np.zeros(p.shape, np.float32); trans = np.ones(x.shape, np.float32)
    alive = np.ones(x.shape, bool); hole = np.zeros(x.shape, bool)
    for _ in range(900):
        idx = np.nonzero(alive)
        if not len(idx[0]): break
        P, V = p[idx], v[idx]
        r = np.linalg.norm(P, axis=-1)
        dt = np.clip(0.06 * r, 0.02, 1.2)[:, None]
        acc = lambda q: -1.5 * h2[idx][:, None] * q / (np.linalg.norm(q, axis=-1)[:, None] ** 5)
        Vm = V + acc(P) * dt / 2; Pn = P + Vm * dt; Vn = Vm + acc(Pn) * dt / 2
        cross = P[:, 2] * Pn[:, 2] < 0
        if cross.any():
            t = (P[cross, 2] / (P[cross, 2] - Pn[cross, 2]))[:, None]
            q = P[cross] + (Pn[cross] - P[cross]) * t
            rr = np.linalg.norm(q, axis=-1); phi = np.arctan2(q[:, 1], q[:, 0])
            on = (rr > rin) & (rr < rout)
            e = np.clip((rr - rin) / .35, 0, 1) * np.clip((rout - rr) / (rout - rin) * 1.5, 0, 1) ** 1.4
            beta = np.sqrt(.5 / np.maximum(rr, 1.6))
            vel = np.stack([-np.sin(phi), np.cos(phi)], -1) * beta[:, None]
            d = V[cross]; d = d / np.linalg.norm(d, axis=-1)[:, None]
            g = np.sqrt(1 - beta ** 2) / (1 + np.sum(vel * d[:, :2], -1)) * np.sqrt(np.maximum(1 - 1 / np.maximum(rr, 1.05), 0))
            em = (rin / rr) ** 1.1 * g ** 2.2 * (1 + .30 * streaks(rr, phi, seed)) * 1.25 * gain
            al = e * .93 * on
            ii = tuple(k[cross] for k in idx)
            col[ii] += (trans[ii] * al)[:, None] * ramp(em) * np.clip(em * 1.6, 0, 1)[:, None]
            trans[ii] *= 1 - al
        p[idx], v[idx] = Pn, Vn
        rn = np.linalg.norm(Pn, axis=-1)
        fell = rn < 1.02
        gone = (rn > D * 1.15) & (np.sum(Pn * Vn, -1) > 0)
        ii = tuple(k[fell] for k in idx); hole[ii] = True
        ii = tuple(k[fell | gone] for k in idx); alive[ii] = False
    trans[hole | alive] = 0
    out = np.concatenate([col, 1 - trans[..., None]], -1)
    return out.reshape(h, ss, w, ss, 4).mean((1, 3))
