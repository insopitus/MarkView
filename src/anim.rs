//! The springs block dragging uses: a scalar one for opacities and scales, and
//! a damped spring per axis for a row's place.

/// A damped spring per axis; the layout uses (x, y, width), the drop wash (x, y, width, height).
#[derive(Clone, Copy)]
pub(crate) struct Spring<const N: usize = 3> { pub p: [f32; N], pub v: [f32; N], pub target: [f32; N], remainder: [f32; N] }
impl<const N: usize> Spring<N> {
    pub(crate) fn new(p: [f32; N]) -> Self { Self::from_to(p, p) }
    pub(crate) fn from_to(p: [f32; N], target: [f32; N]) -> Self { Self { p, v: [0.; N], target, remainder: [0.; N] } }
    pub(crate) fn step(&mut self, dt: f32) -> bool {
        if self.p == self.target && self.v == [0.; N] { self.remainder = [0.; N]; return false; }
        let mut moving = false;
        for i in 0..N {
            if self.p[i] == self.target[i] && self.v[i] == 0. { self.remainder[i] = 0.; continue; }
            // Integrate relative to the target. At a deep row's absolute y a substep can be
            // smaller than one float increment, leaving the spring requesting frames forever.
            let mut distance = (self.p[i] - self.target[i]) + self.remainder[i];
            for _ in 0..4 {
                self.v[i] += (-420. * distance - 31. * self.v[i]) * dt / 4.;
                distance += self.v[i] * dt / 4.;
            }
            self.p[i] = self.target[i] + distance;
            self.remainder[i] = distance - (self.p[i] - self.target[i]);
            if distance.abs() < 0.05 && self.v[i].abs() < 0.1 { self.p[i] = self.target[i]; self.v[i] = 0.; self.remainder[i] = 0.; }
            else { moving = true; }
        }
        moving
    }
}

/// A scalar spring for opacities and scales: `k` stiffness, `c` damping
/// (critical at 2√k; below that it overshoots, which is what the pops want).
#[derive(Clone, Copy)]
pub(crate) struct Fade { pub p: f32, pub v: f32, pub to: f32, k: f32, c: f32 }
impl Fade {
    pub(crate) const fn new(p: f32, k: f32, c: f32) -> Self { Self { p, v: 0., to: p, k, c } }
    pub(crate) fn from(mut self, p: f32, to: f32) -> Self { self.p = p; self.to = to; self.v = 0.; self }
    pub(crate) fn step(&mut self, dt: f32) -> bool {
        if self.p == self.to && self.v == 0. { return false; }
        for _ in 0..4 {
            self.v += (self.k * (self.to - self.p) - self.c * self.v) * dt / 4.;
            self.p += self.v * dt / 4.;
        }
        if (self.p - self.to).abs() < 0.002 && self.v.abs() < 0.02 { self.p = self.to; self.v = 0.; false } else { true }
    }
    pub(crate) fn unit(&self) -> f32 { self.p.clamp(0., 1.) }
}

pub(crate) const QUICK: Fade = Fade::new(0., 520., 46.);
