interface SwitchProps {
  checked: boolean;
  label: string;
  onChange: (checked: boolean) => void;
}

/** A switch (SwiftUI's Toggle). The row label is `label`, and it is also used for screen readers */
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
