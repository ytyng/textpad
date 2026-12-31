export function zeroPadding(num: number, length: number) {
  return ('0000000000' + num).slice(-length)
}

/**
 * Date を YYYY-MM-DD の形式の文字列に変換
 */
export function getDateString(date: Date) {
  const year = date.getFullYear()
  const month = date.getMonth() + 1
  const day = date.getDate()
  return `${year}-${zeroPadding(month, 2)}-${zeroPadding(day, 2)}`
}

/**
 * Date を HH:MM または HH:MM:SS の形式の文字列に変換
 */
export function getTimeString(date: Date, {withSeconds = false} = {} as { withSeconds?: boolean }) {
  const hour = date.getHours()
  const minute = date.getMinutes()
  if (!withSeconds) {
    return `${zeroPadding(hour, 2)}:${zeroPadding(minute, 2)}`
  }
  const second = date.getSeconds()
  return `${zeroPadding(hour, 2)}:${zeroPadding(minute, 2)}:${zeroPadding(second, 2)}`
}

/**
 * Date を YYYY-MM-DD HH:MM (:SS) の形式の文字列に変換
 */
export function getDateTimeString(date: Date, {withSeconds = false} = {} as { withSeconds?: boolean }) {
  return `${getDateString(date)} ${getTimeString(date, {withSeconds})}`
}

/**
 * languageCode を省略するとブラウザの言語で選ぶ
 */
function enJa(enValue: string, jaValue: string, languageCode?: string) {
  if (!languageCode && typeof window !== 'undefined' && window.navigator) {
    languageCode = window.navigator.language
  }
  return languageCode === 'ja' ? jaValue : enValue
}

/**
 * 現在時刻との差を人間が読みやすい形式で返す
 */
export function humanReadableTime(timestampMS: number, languageCode?: string) {
  const diff = Date.now() - timestampMS
  if (0 < diff) {
    return humanReadableTimePast(diff, languageCode)
  } else {
    return humanReadableTimeFuture(diff, languageCode)
  }
}

function humanReadableTimePast(diff: number, languageCode?: string) {
  const sec = Math.floor(diff / 1000)
  if (sec < 5) {
    return enJa('Now', '今', languageCode)
  }
  if (sec < 120) {
    return enJa(`${sec} seconds ago`, `${sec}秒前`, languageCode)
  }
  const min = Math.floor(sec / 60)
  if (min < 120) {
    return enJa(`${min} minutes ago`, `${min}分前`, languageCode)
  }
  const hour = Math.floor(min / 60)
  if (hour < 48) {
    return enJa(`${hour} hours ago`, `${hour}時間前`, languageCode)
  }
  const day = Math.floor(hour / 24)
  if (day < 60) {
    return enJa(`${day} days ago`, `${day}日前`, languageCode)
  }
  return humanReadableMonthsOrYears(day, 'past', languageCode)
}

function humanReadableTimeFuture(diff: number, languageCode?: string) {
  const sec = Math.floor(-diff / 1000)
  if (sec < 5) {
    return enJa('Now', '今', languageCode)
  }
  if (sec < 120) {
    return enJa(`${sec} seconds later`, `${sec}秒後`, languageCode)
  }
  const min = Math.floor(sec / 60)
  if (min < 120) {
    return enJa(`${min} minutes later`, `${min}分後`, languageCode)
  }
  const hour = Math.floor(min / 60)
  if (hour < 48) {
    return enJa(`${hour} hours later`, `${hour}時間後`, languageCode)
  }
  const day = Math.floor(hour / 24)
  if (day < 60) {
    return enJa(`${day} days later`, `${day}日後`, languageCode)
  }
  return humanReadableMonthsOrYears(day, 'future', languageCode)
}

function humanReadableMonthsOrYears(days: number, direction: 'past' | 'future', languageCode?: string) {
  const years = Math.floor(days / 365)
  // 24 approximate months end ten days before two full years.
  const months = Math.min(Math.floor(days / 30), 23)
  const en = years < 2 ? `${months} months` : `${years} years`
  const ja = years < 2 ? `${months}ヶ月` : `${years}年`
  return direction === 'past'
    ? enJa(`${en} ago`, `${ja}前`, languageCode)
    : enJa(`${en} later`, `${ja}後`, languageCode)
}
