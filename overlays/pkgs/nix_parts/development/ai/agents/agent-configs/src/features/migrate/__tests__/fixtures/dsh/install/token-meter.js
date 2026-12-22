// Fixture: dsh's installed token meter, patched by the dsh wrapper's
// `patch_token_meter` (the stock constant is 4).
const CHARS_PER_TOKEN = 2.6;
const BLOCK_OVERHEAD = 4;
export function estimateText(text) {
  return Math.ceil(text.length / CHARS_PER_TOKEN) + BLOCK_OVERHEAD;
}
