/**
 * Linux native window test. Run in an unlocked X11 session at the requested refresh rate.
 * TypeScript drives continuous wheel input and receives X11 Present completion events.
 */
import { execFileSync, spawn, type ChildProcess } from 'node:child_process'
import { dlopen, toBuffer } from 'node:ffi'
import {
  createWriteStream,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync
} from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { setTimeout as delay } from 'node:timers/promises'

const [mode, binaryPath, outputPath, repetitionsArg = '1', inputHzArg = '60'] =
  process.argv.slice(2)
const repetitions = Number(repetitionsArg)
const inputHz = Number(inputHzArg)
if (
  (mode !== 'measure' && mode !== 'screenshots') ||
  !binaryPath ||
  !outputPath ||
  !process.env.DISPLAY ||
  !Number.isInteger(repetitions) ||
  repetitions < 1 ||
  !Number.isInteger(inputHz) ||
  inputHz < 1 ||
  inputHz > 1000
) {
  throw new Error(
    'Usage in X11: node desktop-perf.ts <measure|screenshots> <binary> <output-dir> [repetitions] [input-hz]'
  )
}
const binary = resolve(binaryPath)
const output = resolve(outputPath)
const [width, height] = [960, 740]
const windowEnv = {
  ...process.env,
  WAYLAND_DISPLAY: undefined,
  WINIT_X11_SCALE_FACTOR: '1'
}
mkdirSync(output, { recursive: true })

interface Presentation {
  receivedAt: number
  refresh: number
  skipped: boolean
  time: number
}

async function click(window: string, x: number, y: number) {
  move(window, x, y)
  await delay(240)
  xdo('mousedown', 1)
  await delay(40)
  xdo('mouseup', 1)
  await delay(450)
}

function completion(child: ChildProcess) {
  return new Promise<null | number>((done, reject) => {
    child.once('error', reject)
    child.once('close', done)
  })
}

function fixture() {
  const profile = mkdtempSync(join(tmpdir(), 'galgame-desktop-perf-'))
  const covers = join(profile, 'covers')
  mkdirSync(covers)
  const sources = Array.from({ length: 8 }, (_, index) => {
    const target = join(covers, `source-${index}.jpg`)
    const source = join(import.meta.dirname, '..', 'assets', 'demo', `cover-${index}.jpg`)
    run(
      'magick',
      source,
      '-resize',
      '1600x2100^',
      '-gravity',
      'center',
      '-extent',
      '1600x2100',
      '-quality',
      '92',
      target
    )
    return readFileSync(target)
  })
  const day = new Date().toISOString().slice(0, 10)
  let config = '[settings.appearance]\nlanguage = "zh-CN"\ntheme = "dark"\n'
  const uid = readFileSync('/etc/machine-id', 'utf8').trim()
  config += `\n[[devices]]\nuid = ${JSON.stringify(uid)}\nname = "Perf device"\n[devices.variables]\n`
  for (let index = 0; index < 128; index++) {
    config += `path_${index} = "/games/library-${index}"\n`
  }
  for (let index = 0; index < 512; index++) {
    const image = join(covers, `game-${index}.jpg`)
    writeFileSync(
      image,
      Buffer.concat([sources[index % sources.length]!, Buffer.from(String(index))])
    )
    config += `\n[[games]]\nid = ${index + 1}\nname = "测试游戏 ${index + 1}"\nimageUrl = ${JSON.stringify(image)}\nuseTime = [${60 + index}, 0]\n[games.dailyPlaytime]\n"${day}" = ${60 + index}\n`
  }
  writeFileSync(join(profile, 'config.toml'), config)
  return profile
}

function intervals(times: number[]) {
  return times.slice(1).map((time, index) => time - times[index]!)
}

async function measure(
  window: string,
  samples: Presentation[],
  name: string,
  x: number,
  y: number,
  scrollUp = false,
  reverseEvery?: number
) {
  move(window, x, y)
  await delay(120)
  const ticks = Math.round((130 * inputHz) / 60)
  const burst = reverseEvery ?? ticks
  const actions = Array.from({ length: Math.ceil(ticks / burst) }, (_, index) => [
    'click',
    '--repeat',
    String(Math.min(burst, ticks - index * burst)),
    '--delay',
    String(Math.round(1000 / inputHz)),
    (index % 2 === 0 ? scrollUp : !scrollUp) ? '4' : '5'
  ]).flat()
  const start = performance.now()
  const input = spawn('xdotool', actions)
  if ((await completion(input)) !== 0) throw new Error('Scroll input failed')
  const end = performance.now()
  await delay(180)
  const active = samples.filter(
    frame => frame.receivedAt >= start && frame.receivedAt <= end
  )
  const presented = active.filter(frame => !frame.skipped)
  writeFileSync(
    join(output, `${name}-frames.json`),
    JSON.stringify({ active, end, start }, null, 2)
  )
  if (presented.length < 2) throw new Error(`${name}: no usable Present completion data`)
  const elapsed = (end - start) / 1000
  return {
    firstPresentationMs: Number((presented[0]!.receivedAt - start).toFixed(1)),
    inputHz,
    inputSeconds: Number(elapsed.toFixed(2)),
    presentationIntervals: stats(intervals(presented.map(frame => frame.time))),
    presentationsPerSecond: Number((presented.length / elapsed).toFixed(1)),
    scenario: name,
    skippedPresentations: active.length - presented.length
  }
}

function move(window: string, x: number, y: number) {
  xdo('mousemove', '--window', window, x, y)
}

// The Xlib event structures are the LP64 layout from Xlib.h and Xpresent.h.
function observePresent(window: string) {
  if (process.platform !== 'linux' || process.arch !== 'x64') {
    throw new Error('The Present observer requires Linux x86-64')
  }
  const x11 = dlopen('libX11.so.6', {
    XCloseDisplay: { arguments: ['pointer'], return: 'i32' },
    XFreeEventData: { arguments: ['pointer', 'pointer'] },
    XGetEventData: { arguments: ['pointer', 'pointer'], return: 'i32' },
    XNextEvent: { arguments: ['pointer', 'pointer'], return: 'i32' },
    XOpenDisplay: { arguments: ['pointer'], return: 'pointer' },
    XPending: { arguments: ['pointer'], return: 'i32' },
    XSync: { arguments: ['pointer', 'i32'], return: 'i32' }
  })
  const present = dlopen('libXpresent.so.1', {
    XPresentQueryExtension: {
      arguments: ['pointer', 'pointer', 'pointer', 'pointer'],
      return: 'i32'
    },
    XPresentSelectInput: { arguments: ['pointer', 'u64', 'u32'], return: 'u64' }
  })
  const x = x11.functions
  const display = x.XOpenDisplay(0n)
  if (!display) throw new Error('Cannot open X11 display')
  const opcode = Buffer.alloc(4)
  if (
    !present.functions.XPresentQueryExtension(
      display,
      opcode,
      Buffer.alloc(4),
      Buffer.alloc(4)
    )
  ) {
    x.XCloseDisplay(display)
    throw new Error('X11 Present extension is unavailable')
  }
  // PresentCompleteNotifyMask, then synchronize before producing input.
  present.functions.XPresentSelectInput(display, BigInt(window), 2)
  x.XSync(display, 0)
  const event = Buffer.alloc(192)
  const samples: Presentation[] = []
  const poll = setInterval(() => {
    while (x.XPending(display)) {
      x.XNextEvent(display, event)
      // GenericEvent, PresentCompleteNotify. Other window events are unrelated.
      if (
        event.readInt32LE(0) !== 35 ||
        event.readInt32LE(32) !== opcode.readInt32LE(0) ||
        event.readInt32LE(36) !== 1 ||
        !x.XGetEventData(display, event)
      )
        continue
      const data = toBuffer(event.readBigUInt64LE(48), 82)
      if (data.readUInt8(80) === 0) {
        samples.push({
          receivedAt: performance.now(),
          refresh: Number(data.readBigUInt64LE(72)),
          skipped: data.readUInt8(81) === 2,
          time: Number(data.readBigUInt64LE(64)) / 1000
        })
      }
      x.XFreeEventData(display, event)
    }
  }, 4)
  return {
    samples,
    stop() {
      clearInterval(poll)
      x.XCloseDisplay(display)
      present.lib.close()
      x11.lib.close()
    }
  }
}

function run(command: string, ...args: string[]) {
  return execFileSync(command, args, { encoding: 'utf8', timeout: 15_000 }).trim()
}

async function screenshot(window: string, name: string, previousName?: string) {
  const file = join(output, `${name}.png`)
  const previous = previousName && readFileSync(join(output, `${previousName}.png`))
  for (let repeat = 0; repeat < 12; repeat++) {
    run('magick', 'import', '-window', window, file)
    if (
      Number(run('magick', 'identify', '-format', '%k', file)) > 64 &&
      (!previous || !previous.equals(readFileSync(file)))
    )
      return
    // Composited content can lag the window resize by more than one refresh.
    // oxlint-disable-next-line no-await-in-loop
    await delay(100)
  }
  throw new Error(`Blank or unchanged window capture: ${name}`)
}

async function startApp(name: string, args: string[]) {
  const child = spawn(binary, args, {
    env: {
      ...windowEnv,
      RUST_LOG: 'warn,plico_wgpu=info'
    },
    stdio: ['ignore', 'pipe', 'pipe']
  })
  const finished = completion(child)
  const log = createWriteStream(join(output, `${name}.log`))
  let adapter: string | undefined
  for (const stream of [child.stdout, child.stderr]) {
    createInterface({ input: stream }).on('line', line => {
      const now = performance.now()
      log.write(`${now.toFixed(3)} ${line}\n`)
      if (line.includes('adapter=AdapterInfo')) adapter = line
    })
  }
  const stop = async () => {
    child.kill()
    await finished
    log.end()
  }
  try {
    let window = ''
    for (let attempt = 0; !window && attempt < 60; attempt++) {
      if (child.exitCode !== null) throw new Error(`App exited with ${child.exitCode}`)
      try {
        window = xdo(
          'search',
          '--onlyvisible',
          '--pid',
          child.pid!,
          '--name',
          'GalgameManager'
        ).split('\n')[0]!
      } catch {
        // The next attempt depends on waiting for the X11 window to be mapped.
        // oxlint-disable-next-line no-await-in-loop
        await delay(100)
      }
    }
    if (!window) throw new Error('Application window did not become visible')
    xdo('windowsize', '--sync', window, width, height)
    xdo('windowactivate', '--sync', window)
    return { adapter: () => adapter, stop, window }
  } catch (error) {
    await stop()
    throw error
  }
}

function stats(values: number[]) {
  if (!values.length) return null
  const sorted = values.toSorted((a, b) => a - b)
  return {
    maxMs: Number(sorted.at(-1)!.toFixed(1)),
    over50Ms: values.filter(value => value > 50.1).length,
    p50Ms: Number(sorted[Math.ceil(sorted.length * 0.5) - 1]!.toFixed(1)),
    p95Ms: Number(sorted[Math.ceil(sorted.length * 0.95) - 1]!.toFixed(1))
  }
}

function xdo(...args: (number | string)[]) {
  return run('xdotool', ...args.map(String))
}

if (mode === 'screenshots') {
  const app = await startApp('screenshots', ['--demo', '--demo-games', '8'])
  try {
    await delay(900)
    const id = app.window
    move(id, 55, 37)
    await screenshot(id, '01-library')
    await click(id, 55, 87)
    await click(id, 215, 95)
    await screenshot(id, '02-plugins', '01-library')
    await click(id, 55, 187)
    await delay(550)
    await click(id, 570, 77)
    await screenshot(id, '03-device-settings', '02-plugins')
    await click(id, 55, 137)
    await screenshot(id, '04-statistics', '03-device-settings')
    move(id, 585, 370)
    await screenshot(id, '04-statistics-hover', '04-statistics')
    move(id, 25, 230)
    await delay(300)
    await click(id, 902, 579)
    await screenshot(id, '05-daily-playtime', '04-statistics')
    await click(id, 750, 183)
    await click(id, 55, 37)
    move(id, 240, 311)
    await delay(350)
    await click(id, 184, 316)
    await screenshot(id, '06-game-edit', '05-daily-playtime')
    await click(id, 750, 64)
    move(id, 240, 311)
    await delay(350)
    await click(id, 239, 316)
    await delay(650)
    await click(id, 292, 316)
    await screenshot(id, '07-save-manager', '06-game-edit')
  } finally {
    await app.stop()
  }
} else {
  async function measureRun(repetition: number) {
    const profile = fixture()
    const scenarios = []
    const suffix = `-${repetition}`
    try {
      const app = await startApp(`performance${suffix}`, ['--profile', profile])
      try {
        console.log(
          app.adapter() ?? `See performance${suffix}.log for the graphics adapter`
        )
        const observer = observePresent(app.window)
        try {
          scenarios.push(
            await measure(
              app.window,
              observer.samples,
              `cold-library-scroll${suffix}`,
              515,
              424
            )
          )
          await delay(650)
          scenarios.push(
            await measure(
              app.window,
              observer.samples,
              `warm-library-scroll${suffix}`,
              515,
              424,
              true
            )
          )
          await click(app.window, 55, 137)
          scenarios.push(
            await measure(
              app.window,
              observer.samples,
              `statistics-ranking-scroll${suffix}`,
              625,
              625
            )
          )
          await click(app.window, 55, 187)
          await click(app.window, 570, 77)
          scenarios.push(
            await measure(
              app.window,
              observer.samples,
              `settings-device-scroll${suffix}`,
              840,
              534,
              false,
              24
            )
          )
          xdo('windowsize', app.window, width, 520)
          await click(app.window, 463, 77)
          scenarios.push(
            await measure(
              app.window,
              observer.samples,
              `settings-general-scroll${suffix}`,
              840,
              350,
              false,
              4
            )
          )
        } finally {
          observer.stop()
        }
      } finally {
        await app.stop()
      }
    } finally {
      rmSync(profile, { force: true, recursive: true })
    }
    return scenarios
  }

  const reports = []
  for (let repetition = 1; repetition <= repetitions; repetition++) {
    // Desktop inputs and capture must be exclusive to the active window.
    // oxlint-disable-next-line no-await-in-loop
    reports.push(...(await measureRun(repetition)))
  }
  writeFileSync(join(output, 'performance.json'), JSON.stringify(reports, null, 2) + '\n')
  console.log(JSON.stringify(reports, null, 2))
  const slowSettings = reports.filter(
    report =>
      report.scenario.startsWith('settings-') &&
      (report.presentationsPerSecond < inputHz * 0.85 ||
        (report.presentationIntervals?.p95Ms ?? Infinity) > 2000 / inputHz)
  )
  if (slowSettings.length > 0) {
    throw new Error(
      `Settings scroll missed its frame budget: ${slowSettings.map(report => report.scenario).join(', ')}`
    )
  }
}
