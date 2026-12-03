// CPU-side wavefunction math, ported exactly from AtomViewer.java.
// Rendering evaluates the wavefunction analytically in the shader; these
// routines drive the calibration loop (brightness, scale, bound radius)
// and the 2-D chart panels.

const PI = Math.PI;

export function factorial(f: number): number {
  let res = 1;
  while (f > 1) res *= f--;
  return res;
}

// confluent hypergeometric series M(a; c; z); for orbital states
// a = l+1-n <= 0 so the series terminates exactly.
export function hypser(a: number, c: number, z: number): number {
  let fac = 1;
  let result = 1;
  for (let n = 1; n <= 1000; n++) {
    fac *= (a * z) / (n * c);
    if (fac === 0) return result;
    result += fac;
    a++;
    c++;
  }
  return 0; // convergence failure
}

// associated Legendre P_l^m(x), Numerical Recipes (no CS phase).
export function plgndr(l: number, m: number, x: number): number {
  if (m < 0 || m > l || Math.abs(x) > 1.0) return 0;
  let pmm = 1.0;
  if (m > 0) {
    const somx2 = Math.sqrt((1.0 - x) * (1.0 + x));
    let fact = 1.0;
    for (let i = 1; i <= m; i++) {
      pmm *= -fact * somx2;
      fact += 2.0;
    }
  }
  if (l === m) return pmm;
  let pmmp1 = x * (2 * m + 1) * pmm;
  if (l === m + 1) return pmmp1;
  let pll = 0;
  for (let ll = m + 2; ll <= l; ll++) {
    pll = (x * (2 * ll - 1) * pmmp1 - (ll + m - 1) * pmm) / (ll - m);
    pmm = pmmp1;
    pmmp1 = pll;
  }
  return pll;
}

export function radialNorm(n: number, l: number): number {
  return (
    Math.sqrt((4 * factorial(n + l)) / (n * n * n * n * factorial(n - l - 1))) /
    factorial(2 * l + 1)
  );
}

export function sphericalNorm(l: number, m: number): number {
  return Math.sqrt(((2 * l + 1) * factorial(l - m)) / (4 * PI * factorial(l + m)));
}

// R_nl(r) alone (spherical-harmonic norm divided out), as in getBoundRadius.
export function radialValue(n: number, l: number, r: number): number {
  const rho = (2 * r) / n;
  const rhol = Math.pow(rho, l) * radialNorm(n, l);
  return hypser(l + 1 - n, 2 * l + 2, rho) * rhol * Math.exp(-rho / 2);
}

// Classical turning radius from Veff(r) = E: -1/r + l(l+1)/2r^2 = 1/2n^2
export function getScaleRadius(n: number, l: number): number {
  const b0 = -n * n * 2;
  const c0 = l * (l + 1) * n * n;
  return 0.5 * (-b0 + Math.sqrt(b0 * b0 - 4 * c0));
}

// brightnessCache for one (n, l): weighted mean square of the radial
// function over the same grid the Java version used (dataSize points,
// spacing scale/dataSize).  d = scale / dataSize.
export function brightnessCache(n: number, l: number, d: number, dataSize: number): number {
  let avgsq = 0;
  let vol = 0;
  for (let x = 0; x < dataSize; x++) {
    const r = x * d + 1e-8;
    const val = radialValue(n, l, r);
    avgsq += val * val * val * val * x * x;
    vol += x * x;
  }
  return avgsq / vol;
}

// Outermost radius (atomic units) where the radial envelope squared times
// brightness still exceeds the threshold 32 -- replicates getBoundRadius.
export function getBoundRadius(
  n: number,
  l: number,
  d: number,
  dataSize: number,
  brightness: number,
): number {
  let outer = 0;
  for (let i = 0; i < dataSize; i++) {
    const r = i * d + 1e-8;
    const v = radialValue(n, l, r);
    if (v * v * brightness > 32) outer = i;
  }
  return outer * d;
}