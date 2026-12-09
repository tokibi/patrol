/** コアとの通信の公開API。@tauri-apps/api を import してよいのはこのディレクトリだけ */
export { dispatch } from "./bridge";
export type { SidebarGroupView } from "./generated/SidebarGroupView";
export type { StatusView } from "./generated/StatusView";
export { useViewState } from "./use-view-state";
