import type {
  CheckState,
  HostErrorKind,
  Involvement,
  NoticeView,
  SettingsFileContext,
} from "../../core";
import type { ActivityKind } from "../../core/generated/ActivityKind";

const settingsFileContexts: Record<SettingsFileContext, string> = {
  root: "YAMLの最上位",
  channel: "チャンネル",
  notify: "notify",
  query: "クエリ",
};

const hostErrors: Record<HostErrorKind, string> = {
  auth: "認証エラー",
  rateLimited: "レート制限中",
  network: "接続エラー",
};

const checkStates: Record<CheckState, string> = {
  failure: "Failed",
  pending: "Running",
  success: "Passed",
  skipped: "Skipped",
  cancelled: "Cancelled",
};

const eventKinds: Record<ActivityKind, string> = {
  newMatch: "追加",
  ciFailed: "チェック失敗",
  ciRecovered: "チェック回復",
  reviewApproved: "承認",
  changesRequested: "修正リクエスト",
  newComment: "コメント",
};

const involvements: Record<Involvement | "none", string> = {
  reviewRequested: "レビュー依頼されている",
  authored: "自分が作成した",
  assigned: "アサインされている",
  mentioned: "メンションされている",
  none: "指定なし",
};

const noticeTitles: Record<NoticeView["type"], string> = {
  exportFailed: "設定を書き出せません",
  fileWriteFailed: "ファイルを保存できませんでした",
  fileReadFailed: "設定ファイルを読み込めません",
};

/**
 * The Japanese copy. This object defines the catalog shape (the keys and the value types).
 * `en.ts` satisfies the same shape in English. Copy that takes a value is a function, and English plurals are decided inside the function
 */
export const ja = {
  common: {
    cancel: "キャンセル",
    done: "完了",
    ok: "OK",
    close: "閉じる",
    retry: "再試行",
    draft: "Draft",
    pullRequest: "Pull Request",
    issue: "Issue",
  },
  time: {
    today: "今日",
    yesterday: "昨日",
  },
  sidebar: {
    syncNow: "今すぐ同期",
    syncNowWithLastUpdated: (lastUpdated: string) =>
      `今すぐ同期 · 最終更新 ${lastUpdated}`,
    addChannel: "チャンネルを追加",
    newChannelName: "新しいチャンネル",
    newQueryName: "新しいクエリ",
    settings: "設定",
    unknownChannel: "不明なチャンネル",
    selectChannel: (name: string) => `${name}を選択`,
    goToQuery: (name: string) => `${name}へ移動`,
    addQueryToChannel: "このチャンネルにクエリを追加",
    channelSettings: "チャンネル設定",
    querySettings: "クエリ設定",
    showQueries: "クエリを表示",
    hideQueries: "クエリを隠す",
  },
  channelHeader: {
    channelSettings: "チャンネル設定",
    activity: "アクティビティ",
    hideActivity: "アクティビティを隠す",
    showActivity: "アクティビティを表示",
  },
  feed: {
    noChannels: "チャンネルがありません。サイドバー上部の + で追加できます。",
    noQueries: "クエリがありません。チャンネル行の + で追加できます。",
    searchQueryError: "検索式エラー",
    fix: "修正",
    toggleQuery: (name: string) => `${name}を開閉`,
    hostUnreachable: "接続不可",
    querySettings: "クエリ設定",
    noMatches: "該当なし",
    toggleChecks: "checkの一覧を開閉",
    openJobResult: "ジョブの結果をブラウザで開く",
    moreChecks: (count: number) => `残り${count}件をGitHubで表示`,
    reviewerStates: {
      requested: "レビュー待ち",
      approved: "承認済み",
      changesRequested: "要修正",
      commented: "コメント済み",
    },
    reviewerTitle: (login: string, state: string) => `${login}(${state})`,
    checkStates,
  },
  activity: {
    label: "アクティビティ",
    unread: "未読",
    archive: "アーカイブ",
    archiveAll: "すべてアーカイブ",
    archiveAllTitle: "このチャンネルの未読をすべてアーカイブ",
    emptyUnread: "未読のアクティビティはありません",
    emptyArchived: "アーカイブ済みの履歴はありません",
    eventKinds,
    failedChecks: (count: number) => `${count}件`,
  },
  statusBanner: {
    authError: {
      title: "GitHubの認証が切れています",
      detail: "ターミナルで再認証してください",
    },
    rateLimited: {
      title: "APIレート制限中",
      resumesAt: (time: string) => `${time}に自動で再開します`,
      resumesLater: "しばらく待ってから自動で再開します",
    },
    networkError: {
      title: "オフライン",
      detail: "前回の取得結果を表示しています",
    },
    copyCommand: "クリックしてコマンドをコピー",
  },
  queryEditor: {
    title: "クエリ設定",
    name: "名前",
    namePlaceholder: "例: レビュー待ち・障害対応",
    host: "ホスト",
    channel: "チャンネル",
    searchCriteria: "検索条件",
    modeForm: "フォームで編集",
    modeRaw: "検索式を直接編集",
    kind: "種別",
    involvement: "対象",
    involvements,
    repository: "リポジトリ",
    repositoryPlaceholder: "owner/nameまたはorg:name",
    labels: "ラベル",
    labelsPlaceholder: "カンマ区切り(例: bug, urgent)",
    excludeLabels: "除外ラベル",
    excludeLabelsPlaceholder: "カンマ区切り",
    copySearchQuery: "検索式をコピー",
    copy: "コピー",
    copied: "済",
    searchQuery: "検索式",
    searchHintBefore: "GitHubの検索構文を利用できます(例: ",
    searchHintAfter: ")",
    formUnavailableHint:
      "この検索式はフォームで表現できないため、詳細モードでのみ編集できます",
    deleteQuery: "このクエリを削除",
  },
  channelEditor: {
    title: "チャンネル設定",
    channelName: "チャンネル名",
    name: "名前",
    namePlaceholder: "例: プロダクト開発",
    showInMenuBar: "メニューバーに表示",
    icon: "アイコン",
    notifications: "通知",
    notifyOnNewMatch: {
      label: "新しくマッチしたら通知",
      description: "クエリに新しいPR / Issueが追加されたとき",
    },
    notifyOnCiChange: {
      label: "チェック失敗・回復で通知",
      description: "CIの結果が失敗または回復に変わったとき",
    },
    notifyOnReviewDecision: {
      label: "承認・要修正で通知",
      description: "レビュー結果が更新されたとき",
    },
    notifyOnNewComment: {
      label: "新しいコメントで通知",
      description: "新しいコメントが投稿されたとき",
    },
    moveQueriesTo: (count: number) => `クエリ${count}件の移動先`,
    destination: "移動先",
    chooseDestination: "選択してください",
    moveAndDelete: "移動して削除",
    moveAndDeleteHint: "所属クエリを移動してから、このチャンネルを削除",
    chooseDestinationHint: "移動先を選択すると削除できます",
    deleteChannel: "このチャンネルを削除",
    beginDeleteHint: "所属クエリの移動先を選択して、このチャンネルを削除します",
    noDestinationHint:
      "所属クエリの移動先にできるチャンネルがないため削除できません",
  },
  deleteButton: {
    delete: "削除...",
    confirm: "本当に削除する",
    confirmHint: "もう一度クリックで確定",
  },
  alerts: {
    importConfirm: {
      title: "設定を置き換えますか?",
      replace: "置き換える",
      message: (channelCount: number, queryCount: number) =>
        `現在のチャンネルとクエリを、新しいチャンネル${channelCount}件とクエリ${queryCount}件で置き換えます。この操作は取り消せません。`,
      addedHosts: (hostnames: string[]) =>
        `次のホストが追加されます: ${hostnames.join("、")}\n追加されたホストを利用するには、gh auth login --hostname <ホスト名>でトークンを取得してください。`,
    },
    noticeTitles,
  },
  settings: {
    back: "戻る",
    backToMain: "監視画面に戻る",
    backToMainWithKey: "監視画面に戻る(Esc)",
    title: "設定",
    toClose: "で閉じる",
    general: "一般",
    launchAtLogin: "ログイン時に自動起動",
    launchAtLoginDescription: "macOSの起動時にPatrolを自動で立ち上げます",
    shortcut: {
      panel: {
        label: "パネルの表示 / 非表示",
        description: "どの画面からでもメニューバーパネルを開閉できます",
        field: "パネルの表示/非表示のショートカット",
      },
      window: {
        label: "ウィンドウの表示 / 非表示",
        description:
          "どの画面からでもPatrolのウィンドウを表示 / 非表示にできます",
        field: "ウィンドウの表示/非表示のショートカット",
      },
    },
    shortcutPrompt: "キーを入力…",
    shortcutRecord: "ショートカットを記録",
    shortcutClear: "ショートカットを解除",
    language: {
      label: "言語",
      system: "システムの設定",
      en: "English",
      ja: "日本語",
    },
    displayMode: {
      label: "表示モード",
      description:
        "メニューバーから開くパネルか、Dockに表示される通常のウィンドウで使います",
      panel: "メニューバー",
      window: "ウィンドウ",
    },
    apiHosts: "APIホスト",
    hostsFooterBefore:
      "追加したホストはクエリ設定から選択できます。利用するには ",
    hostsFooterCommand: "gh auth login --hostname <ホスト名>",
    hostsFooterAfter: " で認証してください。",
    defaultHost: "デフォルト",
    pollInterval: "ポーリング間隔",
    pollIntervalFor: (hostname: string) => `${hostname}のポーリング間隔`,
    minutes: (count: number) => `${count}分`,
    seconds: (count: number) => `${count}秒`,
    removeHost: (hostname: string) => `${hostname}を削除`,
    removeHostHint:
      "このホストを削除します。参照中のクエリはエラー表示になります。",
    addHost: "ホストを追加",
    hostname: "ホスト名",
    hostnamePlaceholder: "ホスト名(例: ghes.example.com)",
    add: "追加",
    channelsAndQueries: "チャンネルとクエリ",
    importFooter:
      "編集を適用するかファイルから読み込むと、現在のチャンネルとクエリは置き換えられます。登録済みのAPIホストはそのまま残ります。書き出したファイルはバックアップや別のMacへの移行に利用できます。",
    yaml: "YAML",
    yamlDescription: "編集や貼り付けのあと、適用ボタンで反映します",
    yamlUnavailable: (detail: string) =>
      `現在の設定をYAMLとして表示できません: ${detail}`,
    revert: "元に戻す",
    apply: "適用",
    export: "適用中の設定をファイルに書き出す",
    import: "ファイルから読み込む",
  },
  hostError: hostErrors,
  queryError: {
    host: (kind: HostErrorKind, hostname: string) =>
      `${hostErrors[kind]}(${hostname})`,
    hostNotFound: "ホストが見つかりません",
  },
  settingsFile: {
    line: (line: number) => `${line}行目: `,
    writeFailed: (detail: string) => `YAMLの生成に失敗しました(${detail})`,
    notUtf8: "YAMLの生成に失敗しました(UTF-8ではありません)",
    queryHostMissing: (query: string) =>
      `クエリ「${query}」の取得先ホストが、ホスト一覧に登録されていません`,
    empty: "内容が空です",
    syntax: (problem: string) => `YAMLとして解析できません(${problem})`,
    duplicateKeys: (keys: string[]) =>
      `キー${keys.map((key) => `「${key}」`).join("")}が重複しています`,
    notMapping: (context: SettingsFileContext) =>
      `${settingsFileContexts[context]}は「キー: 値」の形式で記述してください`,
    unknownKey: (
      context: SettingsFileContext,
      key: string,
      allowed: string[]
    ) =>
      `${settingsFileContexts[context]}に不明なキー「${key}」があります(使用できるキー: ${allowed.join(" ")})`,
    missingKey: (context: SettingsFileContext, key: string) =>
      `${settingsFileContexts[context]}に必須のキー「${key}」がありません`,
    notList: (key: string) => `「${key}」にはリストを指定してください`,
    notString: (key: string) => `「${key}」には文字列を指定してください`,
    emptyValue: (key: string) => `「${key}」は空にできません`,
    notBool: (key: string) => `「${key}」にはtrueまたはfalseを指定してください`,
    notUuid: (key: string) => `「${key}」にはUUID形式の値を指定してください`,
    duplicateId: (key: string, id: string) => `${key}「${id}」が重複しています`,
    versionNotInteger: "「version」には整数を指定してください",
    unsupportedVersion: (version: number, supported: number) =>
      `version ${version}には対応していません(対応しているバージョン: ${supported})`,
    tooManyQueries: (max: number) => `クエリは合計${max}件まで登録できます`,
    invalidHostname: (hostname: string) =>
      `ホスト名「${hostname}」は無効です(例: ghes.example.com)`,
  },
};

export type Messages = typeof ja;
