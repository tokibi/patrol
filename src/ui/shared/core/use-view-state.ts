import { useEffect, useState } from "react";

import { subscribeViewState } from "./bridge";
import type { ViewState } from "./generated/ViewState";

/** コアが描画のために持つ状態。初期状態を読み込むまでは null */
export const useViewState = (): ViewState | null => {
  const [state, setState] = useState<ViewState | null>(null);
  useEffect(() => subscribeViewState(setState), []);
  return state;
};
