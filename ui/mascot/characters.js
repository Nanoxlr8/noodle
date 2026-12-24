// Proportions and colours of the two mascots. Units are the 200 x 200 design box used by rig.js.

const COMMON = {
  ink: '#2E1D15',
  glove: '#FFFAF0',
  gloveShade: '#EBDCC6',
  sole: '#FFF3DF',
  mouth: '#7A2A20',
  tongue: '#F08A74',
  blush: '#F0785E',
  glow: '#EE4A2E'
};

export const CHARACTERS = {
  // Rigatoni: a short, chunky, ribbed tube. You can see into the hollow end.
  toni: {
    name: 'Toni',
    crown: 'tube',
    radius: 29, length: 82, stand: 45, rim: 0.31,
    taper: 0.05,
    shoulder: 0.33, shoulderU: 0.86, hipU: 0.46,
    upperArm: 28, foreArm: 28, armWidth: 7,
    thigh: 22, shin: 22, legWidth: 7.6,
    stance: 1, hand: 1, shoe: 1, flex: 1, hop: 1,
    outline: 2.7,
    eyeGap: 0.42, eyeW: 4.9, eyeH: 6.7, faceAt: 0.67, mouthScale: 1, cheekGap: 0.8,
    ribs: 16,
    colors: {
      ...COMMON,
      body: '#F8CC66', light: '#FFEBB2', shade: '#ECB04B', rib: '#DD9E3D', ribLight: '#FFE09A',
      rim: '#FFEFC9', rimEdge: '#CF9140', holeTop: '#E0A24A', holeDeep: '#9A5A24',
      shoe: '#E2502F', shoeShade: '#B93A20',
      leaf: '#5DA557', leafDark: '#37753C'
    }
  },
  // Spaghetti: a tall, slim bundle of strands, tied at the neck, loose at the top.
  sammy: {
    name: 'Sammy',
    crown: 'strands',
    radius: 19.5, length: 90, stand: 47, rim: 0.3,
    taper: 0,
    shoulder: 0.36, shoulderU: 0.82, hipU: 0.5,
    upperArm: 28, foreArm: 28, armWidth: 6,
    thigh: 23, shin: 23, legWidth: 6.4,
    stance: 0.78, hand: 0.94, shoe: 0.92, flex: 0.86, hop: 0.35,
    outline: 2.6,
    eyeGap: 0.43, eyeW: 4.1, eyeH: 5.7, faceAt: 0.7, mouthScale: 0.82, cheekGap: 0.86,
    ribs: 18,
    colors: {
      ...COMMON,
      body: '#FADD84', light: '#FFF3C6', shade: '#EBC25F', rib: '#D9A945', ribLight: '#FFEDB0',
      shoe: '#4F9A5B', shoeShade: '#37753F',
      tie: '#E2502F', tieShade: '#B93A20'
    }
  }
};

// Quiet stage colour behind the mascot, one per body area.
export const STAGE = {
  light: { neck: '#FBE6CC', shoulders: '#F8E0DA', chest: '#E1EAF5', wrists: '#E1EAF5', back: '#E9E1F5', eyes: '#DCEFEA', walk: '#F8EDC6', body: '#F6ECDF' },
  dark: { neck: '#4B3A2B', shoulders: '#4C3432', chest: '#2F3D50', wrists: '#2F3D50', back: '#3B3450', eyes: '#2B4542', walk: '#474026', body: '#3D332C' }
};
