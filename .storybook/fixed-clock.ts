/**
 * 現在時刻を、デモ用のフィクスチャの「いま」に固定する。相対時刻(「3 時間前」)が、いつ開いても同じになる。
 * `use-now.ts` が読み込み時に `Date.now()` を読むため、`preview.ts` がこのファイルを最初に import する
 */
import { NOW_MS } from "../e2e/story-states.ts";

Date.now = () => NOW_MS;
