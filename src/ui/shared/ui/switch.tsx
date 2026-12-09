interface SwitchProps {
  checked: boolean;
  label: string;
  onChange: (checked: boolean) => void;
}

/** スイッチ(SwiftUIのToggle)。行のラベルは `label` で、読み上げにも使う */
export const Switch = ({ checked, label, onChange }: SwitchProps) => (
  <button
    aria-checked={checked}
    aria-label={label}
    className="switch"
    onClick={() => onChange(!checked)}
    role="switch"
    type="button"
  />
);
