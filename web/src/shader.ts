// GLSL raycaster: integrates |psi|^2 along each view ray, replicating
// computeView() of AtomViewer.java in view-space units (the atom cloud
// lives inside a unit-ish sphere, camera at viewDistance).

export const RAY_VERT = `#version 300 es
layout(location = 0) in vec2 aPos;
void main() {
  gl_Position = vec4(aPos, 0.0, 1.0);
}
`;

export const RAY_FRAG = `#version 300 es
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

// phase -> color wheel (same 6-segment ramp as genPhaseColor).
vec3 phaseColor(vec2 psi) {
  float h = atan(psi.y, psi.x) / 6.28318530718;
  h = h < 0.0 ? h + 1.0 : h;
  float s = h * 6.0;
  float i6 = floor(s);
  float f = s - i6;
  if (i6 == 0.0) return vec3(1.0, f, 0.0);
  if (i6 == 1.0) return vec3(1.0 - f, 1.0, 0.0);
  if (i6 == 2.0) return vec3(0.0, 1.0, f);
  if (i6 == 3.0) return vec3(0.0, 1.0 - f, 1.0);
  if (i6 == 4.0) return vec3(f, 0.0, 1.0);
  return vec3(1.0, 0.0, 1.0 - f);
}

void main() {
  vec2 uv = (2.0 * gl_FragCoord.xy - uRes) / uRes;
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
`;

export const COPY_VERT = `#version 300 es
layout(location = 0) in vec2 aPos;
out vec2 vUv;
void main() {
  vUv = aPos * 0.5 + 0.5;
  gl_Position = vec4(aPos, 0.0, 1.0);
}
`;

export const COPY_FRAG = `#version 300 es
precision highp float;
uniform sampler2D uTex;
in vec2 vUv;
out vec4 outColor;
void main() {
  outColor = texture(uTex, vUv);
}
`;