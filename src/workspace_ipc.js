// Bound to one embedded document. Only the host can deliver replies.
(() => {
  const pending = new Map()
  let serial = 0
  window.nimbra = {
    active: true,
    summaryReady(value) {
      window.ipc.postMessage(value ? 'summary:on' : 'summary:off')
    },
    summarise() {
      if (this.active) this.onSummary?.()
    },
    openRoom(token) {
      this.room=token
      window.dispatchEvent(new Event('lookout-room'))
    },
    shown(value) {
      this.active = value
      if (value) window.dispatchEvent(new Event('lookout-resume'))
    },
    reply(id, status, encoded) {
      const done = pending.get(id)
      if (!done) return
      pending.delete(id)
      const raw = atob(encoded)
      const bytes = new Uint8Array(raw.length)
      for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i)
      done(new Response([204,205,304].includes(status) ? null : bytes, {status}))
    },
    async request(path, body, headers) {
      const bytes = new Uint8Array(await new Blob([body]).arrayBuffer())
      if (bytes.length > 128 * 1024 * 1024) throw Error('File exceeds 128 MiB')
      const chunks = []
      for (let i=0; i<bytes.length; i+=24576)
        chunks.push(btoa(String.fromCharCode(...bytes.subarray(i,i+24576))))
      const id = ++serial
      return new Promise((resolve,reject) => {
        pending.set(id,resolve)
        try {
          window.ipc.postMessage(JSON.stringify({id, request:{route:'/'+path,headers}, data:chunks.join('')}))
        } catch (e) { pending.delete(id); reject(e) }
      })
    }
  }
})()
