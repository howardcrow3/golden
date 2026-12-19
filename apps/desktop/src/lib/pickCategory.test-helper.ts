/** Test helpers for the category picker (CategoryPick / TbCategoryPicker). */
import { fireEvent, screen } from "@testing-library/svelte";

/** The picker's field (a button) with this accessible name. */
export function pickerField(label: string): HTMLButtonElement {
  return screen.getAllByLabelText(label).find((e) => e.tagName === "BUTTON") as HTMLButtonElement;
}

/** The category the picker shows as chosen ("" for none). */
export function pickedCategory(label: string): string {
  return pickerField(label).dataset.value ?? "";
}

/** Open the picker, type `name` and press Enter: picks the best match, or creates it. */
export async function pickCategory(label: string, name: string): Promise<void> {
  await screen.findAllByLabelText(label);
  await fireEvent.click(pickerField(label));
  const q = await screen.findByLabelText(`Search ${label.toLowerCase()}`);
  await fireEvent.input(q, { target: { value: name } });
  await fireEvent.keyDown(q, { key: "Enter" });
}
