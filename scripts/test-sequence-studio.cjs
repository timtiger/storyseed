// Optional local Studio integration. Run via test-sequence.py --studio with jsdom installed.
const assert = require('node:assert/strict')
const { JSDOM } = require('jsdom')
const url = require('node:fs').readFileSync(process.argv[2], 'utf8').trim()
async function verify() {
  const dom = new JSDOM(await (await fetch(url)).text(), {
    url, runScripts: 'dangerously',
    beforeParse(w) {
      w.fetch = (path, options) => fetch(new URL(path, url), options)
      w.structuredClone = structuredClone
      w.HTMLDialogElement.prototype.showModal = function(){this.open=true}
      w.HTMLDialogElement.prototype.close = function(){this.open=false}
      w.HTMLMediaElement.prototype.play = async () => {}
      w.HTMLMediaElement.prototype.load = w.HTMLMediaElement.prototype.pause = () => {}
    }
  })
  try {
    const w = dom.window, $ = id => w.document.getElementById(id)
    for (let i=0; i<200 && !$('speaker').value; i++) await new Promise(r=>setTimeout(r,50))
    assert.equal($('assemble').hidden,false)
    await $('assemble').onclick()
    assert.equal($('version').textContent,'版本 1',$('status').textContent)
    assert.ok($('start').disabled && $('end').disabled && $('remove').disabled)
    assert.ok($('addCue').disabled && $('removeTrack').disabled && $('delay').disabled)
    assert.ok(!$('volume').disabled && !$('addTrack').disabled)
    const shots = () => $('lanes').children[1].children
    const lines = () => $('lanes').children[2].children
    assert.equal(shots().length,3)
    assert.equal(lines().length,6)
    lines()[2].click()
    assert.equal($('dubText').value,'乙')
    $('volume').value='.42'
    $('volume').oninput({target:$('volume')})
    $('addTrack').click()
    assert.ok(!$('removeTrack').disabled && !$('delay').disabled)
    $('delay').value='.1'
    $('delay').oninput({target:$('delay')})
    const drag = { dataTransfer: { setData() {} }, preventDefault() {} }
    shots()[1].ondragstart(drag)
    await shots()[0].ondrop(drag)
    assert.equal(lines()[0].textContent,'乙',$('status').textContent)
    assert.equal($('volume').value,'0.42')
    $('crossfade').value='2'
    await $('crossfade').onchange({target:$('crossfade')})
    assert.equal($('crossfade').value,'0')
    $('crossfade').value='.4'
    await $('crossfade').onchange({target:$('crossfade')})
    assert.equal($('crossfade').value,'0.4')
    await $('later').onclick()
    assert.equal(lines()[2].textContent,'乙')
    await $('save').onclick()
    const saved = await (await fetch(url+'state')).json()
    assert.equal(saved.revision,2,$('status').textContent)
    assert.equal(saved.edit.tracks[2].volume,.42)
    assert.equal(saved.edit.tracks[6].delay,.1)
    assert.equal(saved.edit.crossfade,.4)
    await w.eval('sync(true)')
    lines()[0].click()
    // Intercept every cloud audition, even if the launcher has credentials.
    const originalFetch=w.fetch, originalConfirm=w.confirm
    let sent, prompt
    w.fetch=(path,opts)=>{
      if(path!=='audition')return originalFetch(path,opts)
      sent=JSON.parse(opts.body)
      return new Response(JSON.stringify({error:'mock'}),{status:400})
    }
    const cloud=w.eval('data.speech.doubao'),configured=cloud.configured
    cloud.configured=true
    w.confirm=message=>{prompt=message;return false}
    $('engine').value='doubao'
    $('engine').onchange()
    assert.equal($('voice').options.length,13)
    assert.ok(!$('cloudNotice').hidden&&$('polishField').hidden&&$('three').hidden&&$('seedField').hidden)
    await $('listen').onclick()
    assert.match(prompt,/费用/)
    assert.equal(sent,undefined)
    $('voice').value=''
    $('voice').onchange()
    assert.ok(!$('customField').hidden)
    $('customVoice').value='test_uranus_bigtts'
    $('style').value='轻声说'
    w.confirm=()=>true
    await $('listen').onclick()
    assert.equal(sent.allow_cloud,true)
    assert.equal(sent.voices.a,'test_uranus_bigtts')
    assert.equal(sent.lines.length,1)
    assert.equal(sent.lines[0].style,'轻声说')
    assert.equal(sent.lines[0].seed,undefined)
    assert.equal(sent.lines[0].polish,false)
    cloud.configured=configured
    w.fetch=originalFetch
    w.confirm=originalConfirm
    console.log('PASS: Doubao presets, consent, cancel and custom speaker (mock transport)')
    $('engine').value='qwen17'
    $('engine').onchange()
    assert.ok($('cloudNotice').hidden&&$('customField').hidden&&!$('three').hidden)
    $('voice').value='vivian'
    $('polish').checked=false
    await $('three').onclick()
    assert.ok($('dubInfo').textContent.includes('1.00 秒 / 2.00 秒 / 3.00 秒'),$('dubInfo').textContent)
    assert.ok(!$('takesField').hidden)
    $('takes').value='ast_005'
    $('takes').onchange()
    assert.equal($('seed').value,'43')
    assert.ok(!$('onset').hidden && $('onset').textContent.includes('0.95'))
    $('takes').value='ast_006'
    $('takes').onchange()
    assert.ok($('onset').hidden)
    $('takes').value='ast_005'
    $('takes').onchange()
    assert.equal($('applyLine').disabled,false)
    await $('applyLine').onclick()
    const revised=await (await fetch(url+'state')).json()
    assert.equal(revised.revision,3,$('dubInfo').textContent)
    assert.equal(revised.edit.tracks[0].source,'ast_005')
    assert.equal(revised.edit.tracks[0].delay,saved.edit.tracks[0].delay)
    assert.equal(revised.edit.tracks[6].delay,.1)
    shots()[0].click()
    assert.equal($('directShot').hidden,false)
    await $('directShot').onclick()
    assert.ok($('stage').open,$('status').textContent)
    assert.ok($('savePose').disabled,'no duplicate renders on open')
    const count=$('poseAction').length
    $('addPose').click()
    $('poseKind').value='grin'
    $('poseKind').onchange()
    $('poseStart').value=0
    $('poseEnd').value=2
    await $('samplePose').onclick()
    assert.ok($('poseInfo').textContent)
    assert.ok($('savePose').disabled)
    $('poseEnd').value=12
    $('poseFrame').value=6
    await $('samplePose').onclick()
    assert.match($('poseImage').src,/^data:image\/png;base64,/)
    assert.equal($('savePose').disabled,false,$('poseInfo').textContent)
    assert.equal((await (await fetch(url+'state')).json()).revision,3)
    await $('savePose').onclick()
    const retaken=await (await fetch(url+'state')).json()
    assert.equal(retaken.revision,4,$('poseInfo').textContent)
    assert.notEqual(retaken.edit.clips[0].source,revised.edit.clips[0].source)
    revised.edit.clips[0].source=retaken.edit.clips[0].source
    assert.deepEqual(retaken.edit,revised.edit)
    await $('directShot').onclick()
    assert.equal($('poseAction').length,count+1)
    $('deletePose').click()
    $('cancelPose').click()
    assert.ok(!$('stage').open)
    assert.equal((await (await fetch(url+'state')).json()).revision,4)
    await $('directShot').onclick()
    $('poseActor').value='pair'
    await $('poseActor').onchange()
    $('addPose').click()
    const end=Number($('poseFrame').max)+1
    $('poseStart').value=end-14
    $('poseEnd').value=end
    $('clap').value='.4'
    $('poseFrame').value=end-7
    await $('samplePose').onclick()
    assert.equal($('savePose').disabled,false,$('poseInfo').textContent)
    await $('savePose').onclick()
    assert.equal((await (await fetch(url+'state')).json()).revision,5,$('poseInfo').textContent)
    await $('directShot').onclick()
    $('poseActor').value='pair'
    await $('poseActor').onchange()
    assert.equal($('poseAction').length,1)
    assert.equal($('poseStart').value,String(end-14))
    assert.equal($('clap').value,'0.4')
    assert.ok($('savePose').disabled)
    // A late preview must never approve a different, unvalidated selection.
    const earlier=$('samplePose').onclick()
    $('palmB').value=$('palmA').value
    $('palmB').oninput()
    await earlier
    assert.ok($('savePose').disabled)
    await $('samplePose').onclick()
    assert.match($('poseInfo').textContent,/different actors/)
    $('cancelPose').click()
    console.log('PASS: action validation, preview, retake, preserve mix and cancel')
    console.log('PASS: three cached Qwen takes, earlier selection and single-shot re-render')
    console.log('PASS: Studio assemble, select, linked controls, drag, move, dissolve, mix and save')
  } finally {
    dom.window.close()
  }
}
verify().catch(err=>{console.error(err);process.exitCode=1})
