import type { HostErrorKind, SettingsFileContext } from "../../core";
import { ja } from "./ja";
import type { Messages } from "./ja";

const plural = (count: number, one: string, other: string) =>
  `${count} ${count === 1 ? one : other}`;

const settingsFileContexts: Record<SettingsFileContext, string> = {
  root: "the top level of the YAML",
  channel: "a channel",
  notify: "notify",
  query: "a query",
};

const hostErrors: Record<HostErrorKind, string> = {
  auth: "Authentication error",
  rateLimited: "Rate limited",
  network: "Connection error",
};

export const en: Messages = {
  common: {
    cancel: "Cancel",
    done: "Done",
    ok: "OK",
    close: "Close",
    retry: "Retry",
    draft: "Draft",
    pullRequest: "Pull Request",
    issue: "Issue",
  },
  time: {
    today: "Today",
    yesterday: "Yesterday",
  },
  sidebar: {
    syncNow: "Sync Now",
    syncNowWithLastUpdated: (lastUpdated) =>
      `Sync Now · Last updated ${lastUpdated}`,
    addChannel: "Add channel",
    newChannelName: "New channel",
    newQueryName: "New query",
    settings: "Settings",
    unknownChannel: "Unknown channel",
    selectChannel: (name) => `Select ${name}`,
    goToQuery: (name) => `Go to ${name}`,
    addQueryToChannel: "Add a query to this channel",
    channelSettings: "Channel settings",
    querySettings: "Query settings",
    showQueries: "Show queries",
    hideQueries: "Hide queries",
  },
  channelHeader: {
    channelSettings: "Channel settings",
    activity: "Activity",
    hideActivity: "Hide activity",
    showActivity: "Show activity",
  },
  feed: {
    noChannels: "No channels yet (add one with + at the top of the sidebar)",
    noQueries: "No queries yet (add one with + on a channel row)",
    searchQueryError: "Search query error",
    fix: "Fix",
    toggleQuery: (name) => `Expand or collapse ${name}`,
    hostUnreachable: "Unreachable",
    querySettings: "Query settings",
    noMatches: "No matches",
    toggleChecks: "Expand or collapse the checks",
    openJobResult: "Open the job result in the browser",
    moreChecks: (count) => `Show ${count} more on GitHub`,
    reviewerStates: {
      requested: "Review requested",
      approved: "Approved",
      changesRequested: "Changes requested",
      commented: "Commented",
    },
    reviewerTitle: (login, state) => `${login} (${state})`,
    checkStates: {
      failure: "Failed",
      pending: "Running",
      success: "Passed",
      skipped: "Skipped",
      cancelled: "Cancelled",
    },
  },
  activity: {
    label: "Activity",
    unread: "Unread",
    archive: "Archive",
    archiveAll: "Archive All",
    archiveAllTitle: "Archive all unread activity in this channel",
    emptyUnread: "No unread activity",
    emptyArchived: "No archived activity",
    eventKinds: {
      newMatch: "Added",
      ciFailed: "Checks failed",
      ciRecovered: "Checks recovered",
      reviewApproved: "Approved",
      changesRequested: "Changes requested",
      newComment: "Comment",
    },
    failedChecks: (count) => plural(count, "check", "checks"),
  },
  statusBanner: {
    authError: {
      title: "GitHub authentication has expired",
      detail: "Sign in again in Terminal",
    },
    rateLimited: {
      title: "API rate limit reached",
      resumesAt: (time) => `Resumes automatically at ${time}`,
      resumesLater: "Resumes automatically after a short wait",
    },
    networkError: {
      title: "Offline",
      detail: "Showing the last fetched results",
    },
    copyCommand: "Click to copy the command",
  },
  queryEditor: {
    title: "Query Settings",
    name: "Name",
    namePlaceholder: "e.g. Needs review, Incident response",
    host: "Host",
    channel: "Channel",
    searchCriteria: "Search criteria",
    modeForm: "Form",
    modeRaw: "Search Query",
    kind: "Type",
    involvement: "Involvement",
    involvements: {
      reviewRequested: "Review requested",
      authored: "Created by me",
      assigned: "Assigned to me",
      mentioned: "Mentions me",
      none: "Any",
    },
    repository: "Repository",
    repositoryPlaceholder: "owner/name or org:name",
    labels: "Labels",
    labelsPlaceholder: "Comma-separated (e.g. bug, urgent)",
    excludeLabels: "Excluded labels",
    excludeLabelsPlaceholder: "Comma-separated",
    copySearchQuery: "Copy search query",
    copy: "Copy",
    copied: "Copied",
    searchQuery: "Search query",
    searchHintBefore: "You can use GitHub search syntax (for example: ",
    searchHintAfter: ")",
    formUnavailableHint:
      "This search query can't be expressed in the form, so it can only be edited as a search query",
    deleteQuery: "Delete this query",
  },
  channelEditor: {
    title: "Channel Settings",
    channelName: "Channel name",
    name: "Name",
    namePlaceholder: "e.g. Product development",
    showInMenuBar: "Show in menu bar",
    icon: "Icon",
    notifications: "Notifications",
    notifyOnNewMatch: {
      label: "Notify on new matches",
      description: "When a new PR or issue is added to a query",
    },
    notifyOnCiChange: {
      label: "Notify when checks fail or recover",
      description: "When CI results change to failed or recovered",
    },
    notifyOnReviewDecision: {
      label: "Notify on approval or requested changes",
      description: "When a review result is updated",
    },
    notifyOnNewComment: {
      label: "Notify on new comments",
      description: "When a new comment is posted",
    },
    moveQueriesTo: (count) => `Move ${plural(count, "query", "queries")} to`,
    destination: "Destination",
    chooseDestination: "Choose a channel",
    moveAndDelete: "Move and Delete",
    moveAndDeleteHint: "Move its queries, then delete this channel",
    chooseDestinationHint: "Choose a destination to delete",
    deleteChannel: "Delete this channel",
    beginDeleteHint:
      "Delete this channel (you choose where to move its queries)",
    noDestinationHint: "Can't delete: no other channel can receive its queries",
  },
  deleteButton: {
    delete: "Delete…",
    confirm: "Confirm Delete",
    confirmHint: "Click again to confirm",
  },
  alerts: {
    importConfirm: {
      title: "Replace Settings?",
      replace: "Replace",
      message: (channelCount, queryCount) =>
        `This replaces your current channels and queries with ${plural(channelCount, "channel", "channels")} and ${plural(queryCount, "query", "queries")}. This can't be undone.`,
      addedHosts: (hostnames) =>
        `These hosts will be added: ${hostnames.join(", ")}\nTo use an added host, get a token with gh auth login --hostname <hostname>.`,
    },
    noticeTitles: {
      exportFailed: "Couldn't Export Settings",
      fileWriteFailed: "Couldn't Save the File",
      fileReadFailed: "Couldn't Read the Settings File",
    },
  },
  settings: {
    back: "Back",
    backToMain: "Back to the feed",
    backToMainWithKey: "Back to the feed (Esc)",
    title: "Settings",
    toClose: "to close",
    general: "General",
    launchAtLogin: "Launch at login",
    launchAtLoginDescription:
      "Start Patrol automatically when you log in to your Mac",
    shortcut: {
      panel: {
        label: "Toggle panel",
        description: "Open or close the menu bar panel from anywhere",
        field: "Shortcut to toggle the panel",
      },
      window: {
        label: "Toggle window",
        description: "Show or hide the Patrol window from anywhere",
        field: "Shortcut to toggle the window",
      },
    },
    shortcutPrompt: "Press Shortcut…",
    shortcutRecord: "Record Shortcut",
    shortcutClear: "Clear shortcut",
    language: {
      label: "Language",
      system: "System default",
      en: ja.settings.language.en,
      ja: ja.settings.language.ja,
    },
    displayMode: {
      label: "Display mode",
      description:
        "Use Patrol as a panel that opens from the menu bar, or as a regular window in the Dock",
      panel: "Menu bar",
      window: "Window",
    },
    apiHosts: "API Hosts",
    hostsFooterBefore:
      "You can choose added hosts in the query settings. To use one, authenticate with ",
    hostsFooterCommand: "gh auth login --hostname <hostname>",
    hostsFooterAfter: ".",
    defaultHost: "Default",
    pollInterval: "Polling interval",
    pollIntervalFor: (hostname) => `Polling interval for ${hostname}`,
    minutes: (count) => `${count} min`,
    seconds: (count) => `${count} sec`,
    removeHost: (hostname) => `Remove ${hostname}`,
    removeHostHint: "Remove this host (queries that use it will show an error)",
    addHost: "Add Host",
    hostname: "Host name",
    hostnamePlaceholder: "Host name (e.g. ghes.example.com)",
    add: "Add",
    channelsAndQueries: "Channels and Queries",
    importFooter:
      "Applying an edit or importing a file replaces your current channels and queries. Your registered API hosts are kept. Use an exported file for backups or to move to another Mac.",
    yaml: "YAML",
    yamlDescription: "Edit or paste, then apply",
    yamlUnavailable: (detail) =>
      `Couldn't show the current settings as YAML: ${detail}`,
    revert: "Revert",
    apply: "Apply",
    export: "Export the applied settings to a file",
    import: "Import from a file",
  },
  hostError: hostErrors,
  queryError: {
    host: (kind, hostname) => `${hostErrors[kind]} (${hostname})`,
    hostNotFound: "Host not found",
  },
  settingsFile: {
    line: (line) => `Line ${line}: `,
    writeFailed: (detail) => `Couldn't generate the YAML (${detail})`,
    notUtf8: "Couldn't generate the YAML (it isn't valid UTF-8)",
    queryHostMissing: (query) =>
      `The host of the query “${query}” isn't in the host list`,
    empty: "The content is empty",
    syntax: (problem) => `Couldn't parse it as YAML (${problem})`,
    duplicateKeys: (keys) =>
      `Duplicate ${keys.length === 1 ? "key" : "keys"}: ${keys.map((key) => `“${key}”`).join(", ")}`,
    notMapping: (context) =>
      `Write ${settingsFileContexts[context]} as “key: value” pairs`,
    unknownKey: (context, key, allowed) =>
      `Unknown key “${key}” in ${settingsFileContexts[context]} (allowed keys: ${allowed.join(", ")})`,
    missingKey: (context, key) =>
      `The required key “${key}” is missing from ${settingsFileContexts[context]}`,
    notList: (key) => `“${key}” must be a list`,
    notString: (key) => `“${key}” must be a string`,
    emptyValue: (key) => `“${key}” can't be empty`,
    notBool: (key) => `“${key}” must be true or false`,
    notUuid: (key) => `“${key}” must be a UUID`,
    duplicateId: (key, id) => `Duplicate ${key}: “${id}”`,
    versionNotInteger: "“version” must be an integer",
    unsupportedVersion: (version, supported) =>
      `Version ${version} isn't supported (supported version: ${supported})`,
    tooManyQueries: (max) => `You can register up to ${max} queries in total`,
    invalidHostname: (hostname) =>
      `The host name “${hostname}” isn't valid (example: ghes.example.com)`,
  },
};
