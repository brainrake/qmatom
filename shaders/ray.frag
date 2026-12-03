#version 300 es
precision highp float;
out vec4 outColor;

uniform vec2 uRes;
uniform vec3 uCam;
uniform vec3 uDirX;      // rot * (1,0,0)
uniform vec3 uDirY;      // rot * (0,1,0)
uniform vec3 uDirZ;      // rot * (0,0,1)
uniform float uRadius;      // bounding-sphere radius (view units)
uniform float uRhoScale;    // view units -> atomic units (scaleBar/2)
uniform float uArayX;
uniform float uArayY;
uniform float uColorMult;
uniform vec2 uOffset;
uniform float uSamples;
uniform bool uColor;
uniform bool uSliced;
uniform int uSliceAxis;
uniform float uSliceVal;
uniform int uStateCount;
uniform vec4 uStateA[48];   // (n, l, mpos, f1)
uniform vec4 uStateB[48];   // (f2, f3, f4, unused)

// M(a;c;z), a = l+1-n <= 0, terminates exactly.
float kummer(float a, float c, float z) {
  float term = 1.0;
  float res = 1.0;
  for (int k = 1; k <= 16; k++) {
    float prev = a + float(k - 1);
    term *= prev * z / ((c + float(k - 1)) * float(k));
    if (prev == 0.0 || abs(term) < 1e-30) break;
    res += term;
  }
  return res;
}

// associated Legendre P_l^m(x), Numerical Recipes.
float plgndr(float l, float m, float x) {
  float pmm = 1.0;
  if (m > 0.0) {
    float somx2 = sqrt((1.0 - x) * (1.0 + x));
    float fact = 1.0;
    for (int i = 1; i <= 16; i++) {
      if (float(i) > m) break;
      pmm *= -fact * somx2;
      fact += 2.0;
    }
  }
  if (l == m) return pmm;
  float pmmp1 = x * (2.0 * m + 1.0) * pmm;
  if (l == m + 1.0) return pmmp1;
  float pll = 0.0;
  for (int ll = int(m + 2.0); ll <= int(l); ll++) {
    pll = (x * (2.0 * float(ll) - 1.0) * pmmp1
           - (float(ll) + m - 1.0) * pmm) / (float(ll) - m);
    pmm = pmmp1;
    pmmp1 = pll;
  }
  return pll;
}

// psi at a view-space point: sum over states of
//   f1..f4 (evolved amplitudes, CS sign folded in)
//   x q(radial * angular) x (cos/sin m phi) components.
void evalAt(vec3 p, out vec2 psi) {
  float r = max(length(p), 1e-4);
  float ct = p.z / r;
  float ph = atan(p.y, p.x);
  psi = vec2(0.0, 0.0);
  for (int i = 0; i < 48; i++) {
    if (i >= uStateCount) break;
    vec4 A = uStateA[i];
    vec4 B = uStateB[i];
    float rho = 2.0 * r * uRhoScale / A.x;
    float rhol = pow(rho, A.y);
    float rad = kummer(A.y + 1.0 - A.x, 2.0 * A.y + 2.0, rho)
              * rhol * exp(-rho * 0.5);
    float ang = plgndr(A.y, A.z, ct);
    float q = rad * ang;
    float cm = cos(A.z * ph);
    float sm = sin(A.z * ph);
    float re = q * (A.w * cm + B.x * sm);
    float im = q * (B.y * cm + B.z * sm);
    psi += vec2(re, im);
  }
}

// OKLCH (polar OKLab) -> sRGB. Hue follows the complex phase, so equal
// phase steps are equally perceptible and every phase keeps the same
// lightness/chroma (no dark-blue / bright-yellow imbalance of the HSB wheel).
vec3 oklchToSrgb(float L, float C, float h) {
  vec3 lab = vec3(L, C * cos(h), C * sin(h));
  vec3 lms = vec3(
    lab.x + 0.3963377774 * lab.y + 0.2158037573 * lab.z,
    lab.x - 0.1055613458 * lab.y - 0.0638541728 * lab.z,
    lab.x - 0.0894841775 * lab.y - 1.2914855480 * lab.z);
  lms = lms * lms * lms;
  vec3 lin = vec3(
     4.0767416621 * lms.x - 3.3077115913 * lms.y + 0.2309699292 * lms.z,
    -1.2684380046 * lms.x + 2.6097574011 * lms.y - 0.3413193965 * lms.z,
    -0.0041960863 * lms.x - 0.7034186147 * lms.y + 1.7076147010 * lms.z);
  lin = clamp(lin, 0.0, 1.0);
  return mix(lin * 12.92, 1.055 * pow(lin, vec3(1.0 / 2.4)) - 0.055,
             step(vec3(0.0031308), lin));
}

vec3 phaseColor(vec2 psi) {
  return oklchToSrgb(0.75, 0.17, atan(psi.y, psi.x));
}

void main() {
  vec2 fc = gl_FragCoord.xy - uOffset;
  vec2 uv = (2.0 * fc - uRes) / uRes;
  float v0x = uv.x * uArayX;
  float v0y = -uv.y * uArayY;
  vec3 dir = v0x * uDirX + v0y * uDirY - uDirZ;
  float camnorm = length(vec3(v0x, v0y, -1.0));

  vec3 acc = vec3(0.0);

  float a = dot(dir, dir);
  float b = 2.0 * dot(uCam, dir);
  float c = dot(uCam, uCam) - uRadius * uRadius;
  float disc = b * b - 4.0 * a * c;
  if (disc >= 0.0) {
    float sq = sqrt(disc);
    float mint = (-b - sq) / (2.0 * a);
    float maxt = (-b + sq) / (2.0 * a);

    if (uSliced) {
      float t = uSliceVal - uCam[uSliceAxis];
      t /= dir[uSliceAxis];
      if (t >= mint && t <= maxt) {
        vec3 p = uCam + dir * t;
        if (abs(p.x) <= 1.0 && abs(p.y) <= 1.0 && abs(p.z) <= 1.0) {
          vec2 psi;
          evalAt(p, psi);
          float fv = dot(psi, psi);
          vec3 col = uColor ? phaseColor(psi) : vec3(1.0);
          acc = col * (fv * 2.0); // pathlen=2, n=1
        }
      }
    } else {
      int maxn = int(uSamples) - 1;
      float tstep = (maxt - mint) / float(maxn);
      float pathlen = (maxt - mint) * camnorm;
      for (int k = 1; k < maxn; k++) {
        float t = mint + float(k) * tstep;
        vec3 p = uCam + dir * t;
        vec2 psi;
        evalAt(p, psi);
        float fv = dot(psi, psi);
        float w = (mod(float(k), 2.0) == 1.0) ? 4.0 : 2.0;
        vec3 col = uColor ? phaseColor(psi) : vec3(1.0);
        acc += col * (fv * w);
      }
      acc *= pathlen / float(maxn);
    }
  }

  acc *= uColorMult;
  float fm = max(acc.r, max(acc.g, acc.b));
  if (fm > 255.0) acc *= 255.0 / fm;
  acc = min(floor(acc), vec3(255.0));
  outColor = vec4(acc / 255.0, 1.0);
}

