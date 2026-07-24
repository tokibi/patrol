#!/bin/bash
# GHMenubarのCPU使用率を監視し、閾値を超え続けたらsample(1)でスタックを採取する。
# アプリ内のHangWatchdogはメインスレッドのハングしか検知できないため、
# UIが固まらないままCPUだけ張り付くケースはこちらで拾う(docs/freeze-diagnostics.md)。
#
# 使い方: ./scripts/freeze-monitor.sh
# 設定は環境変数で上書きできる: THRESHOLD=90 INTERVAL=1 ./scripts/freeze-monitor.sh
set -euo pipefail

PROCESS_NAME="GHMenubar"
THRESHOLD="${THRESHOLD:-80}"              # 採取をトリガーするCPU使用率(%)
SUSTAIN="${SUSTAIN:-2}"                   # 閾値超過がこの回数連続したら採取
INTERVAL="${INTERVAL:-2}"                 # ポーリング間隔(秒)
SAMPLE_DURATION="${SAMPLE_DURATION:-5}"   # sample(1)の採取時間(秒)
COOLDOWN="${COOLDOWN:-60}"                # 採取の最短間隔(秒)
LOG_DIR="${LOG_DIR:-$HOME/Library/Logs/GHMenubar}"

mkdir -p "$LOG_DIR"
echo "monitoring $PROCESS_NAME: threshold=${THRESHOLD}% sustain=${SUSTAIN} interval=${INTERVAL}s -> $LOG_DIR"

consecutive=0
last_capture=0
while true; do
  pid=$(pgrep -x "$PROCESS_NAME" | head -1 || true)
  if [[ -z "$pid" ]]; then
    consecutive=0
    sleep "$INTERVAL"
    continue
  fi

  cpu=$(ps -o %cpu= -p "$pid" 2>/dev/null | tr -d ' ' || true)
  cpu_int=${cpu%%.*}
  if [[ -n "$cpu_int" ]] && (( cpu_int >= THRESHOLD )); then
    consecutive=$((consecutive + 1))
  else
    consecutive=0
  fi

  now=$(date +%s)
  if (( consecutive >= SUSTAIN && now - last_capture >= COOLDOWN )); then
    ts=$(date +%Y%m%d-%H%M%S)
    out="$LOG_DIR/cpu-spike-$ts"
    echo "[$(date '+%F %T')] CPU ${cpu}% (pid $pid) — capturing to $out.sample.txt"
    ps -M -p "$pid" > "$out.threads.txt" 2>&1 || true
    sample "$pid" "$SAMPLE_DURATION" -file "$out.sample.txt" -mayDie > /dev/null 2>&1 \
      || echo "[$(date '+%F %T')] sample failed"
    last_capture=$(date +%s)
    consecutive=0
  fi

  sleep "$INTERVAL"
done
