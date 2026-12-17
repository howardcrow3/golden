// Pictures for goals, drawn for Golden (no stock photos, no other app's art): a line drawing
// over a soft tinted tile. People can also pick their own image, kept small with the goal.

export interface GoalPicture {
  id: string;
  label: string;
  /** Tile tint: two stops of a soft gradient, light theme then dark theme. */
  light: [string, string];
  dark: [string, string];
}

export const PICTURES: GoalPicture[] = [
  { id: "umbrella", label: "Rainy day", light: ["#f6e7c4", "#ecd29a"], dark: ["#4a3d22", "#3a2f1a"] },
  { id: "trip", label: "Trip", light: ["#d9ecef", "#b9dbe0"], dark: ["#1f3b40", "#173034"] },
  { id: "home", label: "Home", light: ["#efe0d2", "#e1c7af"], dark: ["#473629", "#38291f"] },
  { id: "car", label: "Car", light: ["#dfe3ee", "#c4cbe0"], dark: ["#2b3142", "#222735"] },
  { id: "rings", label: "Wedding", light: ["#f3e2e4", "#e6c6cb"], dark: ["#472c31", "#3a2328"] },
  { id: "baby", label: "Baby", light: ["#e4efdc", "#cde2c0"], dark: ["#2e3f28", "#24331f"] },
  { id: "cap", label: "Education", light: ["#e4e0f0", "#cbc3e3"], dark: ["#332d47", "#29243a"] },
  { id: "chair", label: "Retirement", light: ["#f4ead2", "#e9d6a8"], dark: ["#463c25", "#382f1c"] },
  { id: "gift", label: "Gifts", light: ["#f3dfd6", "#e8c3b2"], dark: ["#48302a", "#3a2621"] },
  { id: "paw", label: "Pet", light: ["#ece4d6", "#dccdb4"], dark: ["#3f3729", "#322b20"] },
  { id: "tools", label: "Renovation", light: ["#e2e8e4", "#c6d3ca"], dark: ["#2c3630", "#232b26"] },
  { id: "laptop", label: "Gadget", light: ["#e1e6ea", "#c8d1d8"], dark: ["#2c3238", "#23282d"] },
  { id: "jar", label: "Savings", light: ["#f1e8cf", "#e3d2a3"], dark: ["#443b22", "#372f1b"] },
  { id: "card", label: "Card", light: ["#ebe0ec", "#d8c3da"], dark: ["#3d2d40", "#312434"] },
  { id: "loan", label: "Loan", light: ["#e3e7dc", "#ccd4c0"], dark: ["#323828", "#282d20"] },
  { id: "key", label: "Mortgage", light: ["#efe3d0", "#e0caa8"], dark: ["#463a28", "#382e1f"] },
  { id: "chain", label: "Debt free", light: ["#dcebe4", "#bfdacd"], dark: ["#263d33", "#1e3129"] },
];

const BY_ID = new Map(PICTURES.map((p) => [p.id, p]));

export function picture(id: string): GoalPicture | undefined {
  return BY_ID.get(id);
}

export function isPhoto(image: string): boolean {
  return image.startsWith("data:image/");
}

const WORDS: [RegExp, string][] = [
  [/emergenc|rainy|cushion|buffer|safety/i, "umbrella"],
  [/trip|travel|vacation|holiday|flight/i, "trip"],
  [/wedding|ring|honeymoon/i, "rings"],
  [/baby|child|kid|nursery/i, "baby"],
  [/college|school|tuition|education|529/i, "cap"],
  [/retire/i, "chair"],
  [/gift|christmas|birthday|holiday gifts/i, "gift"],
  [/pet|dog|cat|vet/i, "paw"],
  [/kitchen|reno|remodel|repair|roof/i, "tools"],
  [/laptop|computer|phone|tech|gadget/i, "laptop"],
  [/mortgage/i, "key"],
  [/house|home|down ?payment/i, "home"],
  [/car|truck|vehicle|auto/i, "car"],
  [/card|visa|amex|mastercard|discover/i, "card"],
  [/loan|debt|owe/i, "loan"],
];

/** A fitting picture for a goal's name (and kind), for when none was chosen. */
export function suggestPicture(name: string, payDown = false, group = ""): string {
  if (payDown) {
    if (group === "Mortgage" || /mortgage/i.test(name)) return "key";
    if (group === "Credit card") return "card";
    if (group === "Student loan") return "cap";
    if (group === "Auto loan") return "car";
    if (group === "Line of credit") return "home";
  }
  for (const [re, id] of WORDS) if (re.test(name)) return id;
  return payDown ? "loan" : "jar";
}

/** Shrink a picked image to a small square JPEG data URL, so it stays light to store. */
export async function shrinkImage(file: File, size = 240): Promise<string> {
  const url = URL.createObjectURL(file);
  try {
    const img = new Image();
    await new Promise<void>((ok, bad) => {
      img.onload = () => ok();
      img.onerror = () => bad(new Error("That file isn't a picture Golden can read."));
      img.src = url;
    });
    const c = document.createElement("canvas");
    c.width = c.height = size;
    const s = Math.min(img.width, img.height);
    c.getContext("2d")!.drawImage(img, (img.width - s) / 2, (img.height - s) / 2, s, s, 0, 0, size, size);
    return c.toDataURL("image/jpeg", 0.82);
  } finally {
    URL.revokeObjectURL(url);
  }
}
