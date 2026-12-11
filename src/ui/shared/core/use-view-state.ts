import { useEffect, useState } from "react";

import { subscribeViewState } from "./bridge";
import type { ViewState } from "./generated/ViewState";

/** The state the core holds for rendering. null until the initial state loads */
export const useViewState = (): ViewState | null => {
  const [state, setState] = useState<ViewState | null>(null);
  useEffect(() => subscribeViewState(setState), []);
  return state;
};
