import { getCurrentWindow } from "@tauri-apps/api/window";

export function toggleWindowMaximize(): void {
  void getCurrentWindow().toggleMaximize();
}
