import { M3eSnackbar } from "@m3e/react/snackbar";

/** Runs a call and shows its result or error in a snackbar. */
export async function run<T>(p: Promise<T>, ok?: string): Promise<T | undefined> {
  try {
    const v = await p;
    if (ok) M3eSnackbar.open(ok);
    return v;
  } catch (e) {
    M3eSnackbar.open(String(e), true);
    return undefined;
  }
}
