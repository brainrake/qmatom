// Coefficient tables ported verbatim from AtomViewer.java (Paul Falstad).
// Each table is a flat array of [re, im] pairs for a rotation matrix from
// Lz eigenstates to the alternate basis eigenstates.

export const root2inv = 0.70710678118654752440;
const root6by4 = 0.61237243569579452454;

// l=1 (p) bases
export const l1xArray = [
  0.5, 0, -root2inv, 0, 0.5, 0, root2inv, 0, 0, 0,
  -root2inv, 0, 0.5, 0, root2inv, 0, 0.5, 0,
];
export const l1yArray = [
  0.5, 0, 0, -root2inv, -0.5, 0, 0, -root2inv,
  0, 0, 0, -root2inv, 0.5, 0, 0, root2inv, -0.5, 0,
];

// l=2 (d) bases
export const l2xArray = [
  1 / 4., 0, -1 / 2., 0, root6by4, 0, -1 / 2., 0, 1 / 4., 0,
  -0.5, 0, 0.5, 0, 0, 0, -0.5, 0, 0.5, 0,
  root6by4, 0, 0, 0, -0.5, 0, 0, 0, root6by4, 0,
  -0.5, 0, -0.5, 0, 0, 0, 0.5, 0, 0.5, 0,
  1 / 4., 0, 1 / 2., 0, root6by4, 0, 1 / 2., 0, 1 / 4., 0,
];
export const l2yArray = [
  1 / 4., 0, 0, -1 / 2., -root6by4, 0, 0, 1 / 2., 1 / 4., 0,
  -0.5, 0, 0, 0.5, 0, 0, 0, 0.5, 0.5, 0,
  -root6by4, 0, 0, 0, -0.5, 0, 0, 0, -root6by4, 0,
  -0.5, 0, 0, -0.5, 0, 0, 0, -0.5, 0.5, 0,
  1 / 4., 0, 0, 1 / 2., -root6by4, 0, 0, -1 / 2., 1 / 4., 0,
];

// l=3 (f) bases
export const l3xArray = [
  0.125, 0, -0.306186, 0, 0.484123, 0, -0.559017, 0,
  0.484123, 0, -0.306186, 0, 0.125, 0,
  -0.306186, 0, 0.5, 0, -0.395285, 0, 0, 0,
  0.395285, 0, -0.5, 0, 0.306186, 0,
  0.484123, 0, -0.395285, 0, -0.125, 0, 0.433013, 0,
  -0.125, 0, -0.395285, 0, 0.484123, 0,
  0.559017, 0, 0, 0, -0.433013, 0, 0, 0,
  0.433013, 0, 0, 0, -0.559017, 0,
  0.484123, 0, 0.395285, 0, -0.125, 0, -0.433013, 0,
  -0.125, 0, 0.395285, 0, 0.484123, 0,
  -0.306186, 0, -0.5, 0, -0.395285, 0, 0, 0,
  0.395285, 0, 0.5, 0, 0.306186, 0,
  0.125, 0, 0.306186, 0, 0.484123, 0, 0.559017, 0,
  0.484123, 0, 0.306186, 0, 0.125, 0,
];
export const l3yArray = [
  -0.125, 0, 0, 0.306186, 0.484123, 0, 0, -0.559017,
  -0.484123, 0, 0, 0.306186, 0.125, 0,
  0.306186, 0, 0, -0.5, -0.395285, 0, 0, 0,
  -0.395285, 0, 0, 0.5, 0.306186, 0,
  -0.484123, 0, 0, 0.395285, -0.125, 0, 0, 0.433013,
  0.125, 0, 0, 0.395285, 0.484123, 0,
  0, 0.559017, 0, 0, 0, 0.433013, 0, 0,
  0, 0.433013, 0, 0, 0, 0.559017, 0,
  -0.484123, 0, 0, -0.395285, -0.125, 0, 0, -0.433013,
  0.125, 0, 0, -0.395285, 0.484123, 0,
  0.306186, 0, 0, 0.5, -0.395285, 0, 0, 0, -0.395285, 0,
  0, -0.5, 0.306186, 0,
  -0.125, 0, 0, -0.306186, 0.484123, 0, 0, 0.559017,
  -0.484123, 0, 0, -0.306186, 0.125, 0,
];

// cubic f-orbital coefficients: [m index][7 states, m=-3..3]
export const l3CubicArray = [
  0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0,
  0.559017, 0, 0, 0, -0.433013, 0, 0, 0, 0.433013, 0, 0, 0, -0.559017, 0,
  0, 0.559017, 0, 0, 0, 0.433013, 0, 0, 0, 0.433013, 0, 0, 0, 0.559017,
  0, 0, root2inv, 0, 0, 0, 0, 0, 0, 0, root2inv, 0, 0, 0,
  0, 0, 0, -root2inv, 0, 0, 0, 0, 0, 0, 0, root2inv, 0, 0,
  0.433013, 0, 0, 0, 0.559017, 0, 0, 0, -0.559017, 0, 0, 0, -0.433013, 0,
  0, 0.433013, 0, 0, 0, -0.559017, 0, 0, 0, -0.559017, 0, 0, 0, 0.433013,
];

// sp / sp2 / sp3 hybrid orbital coefficients
export const spHybridArray = [
  -root2inv, 0, 0, 0, -root2inv, 0, 0, 0,
  -root2inv, 0, 0, 0, root2inv, 0, 0, 0,
  0, 0, root2inv, 0, 0, 0, -root2inv, 0,
  0, 0, 0, -root2inv, 0, 0, 0, -root2inv,
];
export const sp2HybridArray = [
  -0.57735, 0, 0.57735, 0, 0, 0, -0.57735, 0,
  -0.57735, 0, -0.288675, -0.5, 0, 0, 0.288675, -0.5,
  -0.57735, 0, -0.288675, 0.5, 0, 0, 0.288675, 0.5,
  0, 0, 0, 0, 1, 0, 0, 0,
];
export const sp3HybridArray = [
  -0.5, 0, -root2inv / 2, root2inv / 2, -0.5, 0, root2inv / 2, root2inv / 2,
  -0.5, 0, root2inv / 2, -root2inv / 2, -0.5, 0, -root2inv / 2, -root2inv / 2,
  -0.5, 0, root2inv / 2, root2inv / 2, 0.5, 0, -root2inv / 2, root2inv / 2,
  -0.5, 0, -root2inv / 2, -root2inv / 2, 0.5, 0, root2inv / 2, -root2inv / 2,
];

export const spHybridText = ["2sp (1)", "2sp (2)", "2px", "2py"];
export const sp2HybridText = ["2sp2 (1)", "2sp2 (2)", "2sp2 (3)", "2pz"];
export const sp3HybridText = ["2sp3 (1)", "2sp3 (2)", "2sp3 (3)", "2sp3 (4)"];

export const l1RealText = ["pz", "px", "py"];
export const l2RealText = ["dz2", "dxz", "dyz", "d(x2-y2)", "dxy"];
export const l3RealText = [
  "fz3", "fxz2", "fyz2", "fz(x2-y2)", "fxyz", "fx(x2-3y2)", "fy(3x2-y2)",
];
export const l3CubicRealText = [
  "fz3", "fx3", "fy3", "fz(x2-y2)", "fxyz", "fx(z2-y2)", "fy(z2-x2)",
];

export const codeLetter = ["s", "p", "d", "f", "g", "h"];