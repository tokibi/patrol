import type { Action, HostView } from "../../shared/core";
import type { Messages } from "../../shared/i18n";
import { useMessages } from "../../shared/i18n";
import { FormRow } from "../../shared/ui/form";
import { PopupButton } from "../../shared/ui/popup-button";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

/** The text of the polling interval. A value not among the options (one that came from a settings file) is shown as is */
const intervalLabel = (seconds: number, t: Messages["settings"]) =>
  seconds >= 60 && seconds % 60 === 0
    ? t.minutes(seconds / 60)
    : t.seconds(seconds);

interface HostRowsProps {
  host: HostView;
  pollIntervalChoices: number[];
  onAction: (action: Action) => void;
}

/**
 * The row for one host. Icon and host name on the left, a subdued "ポーリング間隔" label, a pull-down and a delete button on the right.
 * The default host keeps space for the delete button, so the pull-downs of all hosts line up vertically
 */
export const HostRows = ({
  host,
  pollIntervalChoices,
  onAction,
}: HostRowsProps) => {
  const t = useMessages().settings;
  return (
    <FormRow>
      <div className="flex min-w-0 flex-1 items-center gap-2.5">
        <span className="bg-panel border-separator text-ink-secondary rounded-control flex size-7 shrink-0 items-center justify-center border">
          <SymbolIcon name="globe" size={13} />
        </span>
        <div className="flex min-w-0 items-center gap-2">
          <span className="text-body text-ink truncate font-semibold">
            {host.hostname}
          </span>
          {host.isDefault && (
            <span className="bg-chip text-ink-tertiary text-micro rounded-nested shrink-0 px-1.5 py-px font-medium">
              {t.defaultHost}
            </span>
          )}
        </div>
      </div>
      <div className="flex shrink-0 items-center gap-2">
        <span className="text-micro text-ink-tertiary whitespace-nowrap">
          {t.pollInterval}
        </span>
        <PopupButton
          bordered
          fallbackLabel={intervalLabel(host.pollInterval, t)}
          label={t.pollIntervalFor(host.hostname)}
          onChange={(seconds) =>
            onAction({ type: "setHostPollInterval", hostId: host.id, seconds })
          }
          options={pollIntervalChoices.map((seconds) => ({
            value: seconds,
            label: intervalLabel(seconds, t),
          }))}
          value={host.pollInterval}
        />
        {host.isDefault ? (
          <span aria-hidden="true" className="size-7 shrink-0" />
        ) : (
          <button
            aria-label={t.removeHost(host.hostname)}
            className="text-ink-tertiary hover:bg-notice-critical-badge hover:text-critical rounded-control flex size-7 shrink-0 items-center justify-center transition-colors duration-150"
            onClick={() => onAction({ type: "removeHost", hostId: host.id })}
            title={t.removeHostHint}
            type="button"
          >
            <SymbolIcon name="trash" size={13} />
          </button>
        )}
      </div>
    </FormRow>
  );
};
