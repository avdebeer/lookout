"""Offline integration smoke tests. Requests never reach real providers."""
from pathlib import Path
from playwright.sync_api import sync_playwright
import json,os
APP=Path(__file__).resolve().parents[1]/'nextcloud/lookout'
BASE='https://cloud.test/group/'
card='BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Ada\r\nEMAIL:ada@example.org\r\nCATEGORIES:Team\r\nEND:VCARD'
ical='BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:{0}\r\nUID:test\r\nDTSTAMP:20261231T100000Z\r\nDTSTART:20270101T110000Z\r\nSUMMARY:Check in\r\nATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:me@example.org\r\nEND:{0}\r\nEND:VCALENDAR'
calls=[]
profiles=[{'space':'work','id':'one','uid':'me','name':'Business Cloud','base':BASE},{'space':'home','id':'two','uid':'bob','base':BASE}]
registry={'profiles':profiles,'labels':['Personal','Business','Meeting','Accounting'],'assigned':[]}
mode=None
rules=[]
def dav(rows):
 return '<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:a="urn:ietf:params:xml:ns:carddav">'+''.join('<d:response><d:href>/group/remote.php/dav/'+p+'</d:href><d:propstat><d:prop><d:getetag>"v1"</d:getetag>'+s+'</d:prop><d:status>HTTP/1.1 '+('403 Forbidden' if p.endswith('/hidden') else '200 OK')+'</d:status></d:propstat></d:response>' for p,s in rows)+'</d:multistatus>'
def route(r):
 q=r.request
 u=q.url.split('?')[0]
 f=u.rsplit('/',1)[-1]
 if u.startswith('http://127.0.0.1:8089/') and q.method=='GET':
  p={'':APP/'desktop.html','workspace.js':APP/'js/workspace.js','ical.js':APP/'js/ical.js','style.css':APP/'css/style.css'}.get(f)
  return r.fulfill(path=str(p)) if p else r.abort()
 data=q.post_data_buffer or b''
 if u.startswith(BASE):path=u[len(BASE):];method=q.method
 else:
  assert q.headers['x-lookout']=='example'
  path=q.headers.get('x-path',f);method=q.headers.get('x-method',q.method)
 calls.append((method,path,data,q.headers))
 if path=='context' and mode=='global':
  return r.fulfill(json={'global':'calendar','autoCalendar':True,'mail':[{'name':'Archive','id':'mail1','email':'ada@home.test','space':'home'}],'cloud':profiles,'spaces':[{'id':'work','name':'Work'},{'id':'home','name':'Home'}]})
 if path=='mail-calendar':return r.fulfill(json={'events':[],'skipped':0})
 if path=='open-account':return r.fulfill(json=True)
 if path=='local-search':return r.fulfill(json=[{'name':'Invoice','star':True,'detail':'Local hit'}])
 if path=='ai-route':return r.fulfill(json={'external':False,'model':'local','destination':'localhost'})
 if path=='result-summary':return r.fulfill(json={'text':'Summary of invoice'})
 if path=='expand':return r.fulfill(json={'text':'Bill\nStatement'})
 if path=='context' and mode=='categories':
  return r.fulfill(json={'manage':mode,'registry':{'categories':rules}})
 if path=='categories':
  a=json.loads(data)
  if a['action']=='add':rules.append(a['rule'])
  if a['action']=='edit':rules[rules.index(a['old'])]=a['rule']
  if a['action']=='delete':rules.remove(a['old'])
  return r.fulfill(json={'categories':rules})
 if path=='context' and mode:
  return r.fulfill(json={'manage':mode,'thread':'thread1','subject':'Example','space':'work','spaces':[{'id':'work','name':'Work'},{'id':'home','name':'Home'}],'registry':registry,'sources':[]})
 if path=='labels':
  args=json.loads(data)
  if args['action']=='add': registry['labels'].append(args['name'])
  if args['action']=='toggle':registry['assigned'].append(args['name'])
  if args['action']=='delete':registry['labels'].remove(args['name'])
  return r.fulfill(json=registry)
 if path=='context':return r.fulfill(json={'id':'one','space':'work','spaces':[{'id':'work','name':'Work'}],'registry':registry,'subject':'Quarterly accounts','body':'Invoice data','email':'ada@example.org','from':'Ada','draft':True,'mid':'123','link':'lookout-mail://message/123','sources':['Mail.eml','Item.pdf','Invite.ics'],'uid':'me','base':BASE,'providers':['Ollama','Gemini']})
 if path=='source' and json.loads(data)['index']==2:return r.fulfill(body=ical.format('VEVENT').replace('VERSION:2.0','VERSION:2.0\r\nMETHOD:REQUEST').replace('UID:test','UID:test\r\nORGANIZER:mailto:ada@example.org'))
 if path=='source':return r.fulfill(body=b'example bytes')
 if path=='ai':return r.fulfill(json={'text':'Summarised locally'})
 if path=='billing':return r.fulfill(json={'id':44,'email':'ada@example.org'})
 if mode=='global' and method in ['PROPFIND','REPORT']:
  who={'one':'me','two':'bob'}[q.headers['x-account']]
  assert '/'+who+'/' in path
  if 'calendars/' in path:
   kind='VTODO' if b'VTODO' in data else 'VEVENT'
   rows=[('calendars/'+who+'/work/','<c:calendar/>')] if method=='PROPFIND' else [('calendars/'+who+'/work/item.ics','<c:calendar-data>'+ical.format(kind)+'</c:calendar-data>')]
  elif 'addressbooks/' in path:
   rows=[('addressbooks/users/'+who+'/personal/','<a:addressbook/>')] if method=='PROPFIND' else [('addressbooks/users/'+who+'/personal/ada.vcf','<a:address-data>'+card+'</a:address-data>')]
  else:rows=[('files/'+who+'/Test%20file.pdf','<favorite>1</favorite>'),('files/'+who+'/hidden','')]
  return r.fulfill(status=207,body=dav(rows))
 if method=='PROPFIND':
  if 'addressbooks/' in path:rows=[('addressbooks/users/me/personal/','<a:addressbook/>')]
  elif 'calendars/' in path:rows=[('calendars/me/work/','<c:calendar/>')]
  else:rows=[('files/me/','<d:collection/>'),('files/me/Test%20file.pdf',''),('files/me/hidden','')]
  return r.fulfill(status=207,body=dav(rows))
 if method=='REPORT':
  if 'addressbooks/' in path:rows=[('addressbooks/users/me/personal/ada.vcf','<a:address-data>'+card+'</a:address-data>')]
  else:
   kind='VTODO' if b'VTODO' in data else 'VEVENT'
   rows=[('calendars/me/work/item.ics','<c:calendar-data>'+ical.format(kind)+'</c:calendar-data>')]
  return r.fulfill(status=207,body=dav(rows))
 if path.startswith('remote.php/'):return r.fulfill(body=b'file data' if method=='GET' else b'')
 if path.startswith('index.php/apps/deck/'):return r.fulfill(json=[{'id':1,'title':'Work'}] if method=='GET' else {'id':15})
 v={}
 if 'shares' in path:v={'url':BASE+'s/abcd'} if method=='POST' else [{'id':1,'path':'/test','share_type':3}]
 if 'room' in path:v={'token':'abcd','displayName':'Team'};v=[v] if method=='GET' else v
 if 'cloud/user' in path:v={'email':'me@example.org'}
 if 'taskprocessing' in path:v={'task':{'id':10,'output':{'output':'Assistant response'}}}
 return r.fulfill(json={'ocs':{'meta':{'status':'ok'},'data':v}})
with sync_playwright() as pw:
 b=pw.chromium.launch(executable_path=os.getenv('CHROMIUM','/usr/bin/chromium'),args=['--no-sandbox'])
 page=b.new_page();page.set_default_timeout(4000)
 errors=[];page.on('pageerror',lambda e:errors.append(str(e)));page.on('dialog',lambda d:d.accept());page.route('**/*',route)
 def el(key):return page.locator('#lo-'+key)
 def click(key):
  el(key).click();page.wait_for_function('id=>!document.querySelector("#lo-"+id).disabled',arg=key)
  assert not el('status').evaluate('e=>e.classList.contains("error")'),(key,el('status').inner_text())
 def action(panel,name):
  el(panel).get_by_role('button',name=name,exact=True).first.click()
  page.wait_for_function('()=>!document.querySelector("#lookout button:disabled")')
  assert not el('status').evaluate('e=>e.classList.contains("error")'),(name,el('status').inner_text())
 page.goto('http://127.0.0.1:8089/#example');el('browse').wait_for()
 assert len(calls)==1
 click('browse');assert 'hidden' not in el('filesList').inner_text();action('filesList','Select');click('attach');click('share');action('result','Insert in draft');click('listShares');action('shares','Revoke');click('upload');click('archive');click('sendLink')
 assert any(m=='PUT' and p.endswith('Mail.eml') and d==b'example bytes' for m,p,d,h in calls)
 click('tab-contacts');click('syncContacts');action('cards','Edit');el('person').fill('Ada M');click('saveContact');click('addGroup')
 assert any(m=='PUT' and b'FN:Ada M' in d and h.get('x-match')=='"v1"' for m,p,d,h in calls)
 el('summary').click();click('tab-calendar');click('syncCal');el('source').select_option('2',force=True);click('importInvite');el('source').select_option('0',force=True);action('events','Accept');click('newEvent')
 assert any(m=='PUT' and b'PARTSTAT=ACCEPTED' in d for m,p,d,h in calls)
 click('tab-tasks');click('syncTasks');action('todos','Complete');click('newTask')
 assert any(m=='PUT' and b'STATUS:COMPLETED' in d for m,p,d,h in calls)
 click('tab-talk');click('rooms');click('meet');click('send');click('sendFile')
 click('tab-deck');click('boards');el('member').fill('ada');click('newCard');click('cardFile')
 assert any(p.endswith('/attachments') and b'example bytes' in d for m,p,d,h in calls)
 click('tab-ai')
 assert el('aiInfo').is_hidden()
 el('model').fill('example:cloud')
 assert el('aiInfo').is_visible()
 el('provider').select_option('Gemini')
 assert el('aiInfo').is_visible()
 el('provider').select_option('Ollama')
 assert el('aiInfo').is_hidden()
 click('generate');assert el('output').input_value()=='Summarised locally';click('insert')
 el('provider').select_option('Nextcloud Assistant');assert el('aiInfo').is_visible();click('generate');assert el('output').input_value()=='Assistant response'
 el('job').select_option('Support request');click('generate')
 assert all(el(k).is_hidden() for k in ['toDeck','toTask','fileAI'])
 assert el('insert').is_visible() and el('copy').is_visible()
 click('customer')
 assert not errors,errors
 assert 'Business Cloud · me' in el('user').inner_text()
 assert 'Business Cloud · me' in el('accountList').inner_text()
 assert not page.locator('#lo-login, #lo-addCloud, #lo-logout').count()
 mode='labels'
 page.goto('about:blank');page.goto('http://127.0.0.1:8089/#example')
 el('newTag').fill('House');click('addTag');action('tagList','Apply');action('tagList','Delete')
 assert registry['assigned']==['Personal'] and 'Personal' not in registry['labels'] and 'House' in registry['labels']
 mode='categories'
 page.goto('about:blank');page.goto('http://127.0.0.1:8089/#example')
 el('ruleName').fill('Accounts <test>');el('ruleValue').fill('Invoice');click('saveRule')
 assert rules==[{'name':'Accounts <test>','kind':'subject','value':'Invoice'}]
 assert 'Accounts <test>' in el('ruleList').inner_text() and not el('connect').is_visible()
 action('ruleList','Edit');el('ruleKind').select_option('domain');el('ruleValue').fill('example.org');click('saveRule')
 assert rules[0]['kind']=='domain' and rules[0]['value']=='example.org'
 action('ruleList','Edit');el('ruleKind').select_option('calendar');assert not el('ruleValue').is_visible()
 click('cancelRule');assert rules[0]['kind']=='domain'
 action('ruleList','Delete');assert not rules and not errors
 mode='global'
 page.goto('about:blank');page.goto('http://127.0.0.1:8089/#example')
 def results(n):
  page.wait_for_function('n=>document.querySelectorAll("#lookout .lo-row").length===n',arg=n)
  assert 'Incomplete results' not in page.locator('article').inner_text()
 def nav(title):
  page.locator('nav').get_by_role('button',name=title,exact=True).click()
 results(2)
 assert page.locator('.lo-month button').count()>=28 and any(path=='mail-calendar' for _,path,_,_ in calls)
 assert 'Business Cloud' in page.locator('article').inner_text()
 page.get_by_role('checkbox',name='Business Cloud',exact=False).uncheck()
 results(1)
 page.locator('.lo-row button').first.click()
 page.wait_for_function('()=>document.querySelector("#lo-status").textContent.includes("Opened")')
 assert json.loads(calls[-1][2])=={'id':'two','tab':'calendar'}
 page.get_by_role('checkbox',name='All Accounts').check();results(2)
 nav('Tasks & notes');results(2)
 page.get_by_label('Task status').select_option('Completed');results(0)
 nav('Contacts');results(2);assert 'Ada' in page.locator('article').inner_text()
 nav('Chat');results(2)
 nav('Files');results(2)
 assert 'hidden' not in page.locator('article').inner_text()
 nav('Unified search');page.get_by_role('searchbox').fill('Invoice');page.get_by_role('searchbox').press('Enter');results(1)
 page.get_by_role('button',name='Suggest keywords').click()
 page.get_by_role('button',name='Statement').wait_for()
 assert json.loads(calls[-1][2])['query']=='Invoice' and not errors
 page.get_by_role('button',name='Summarise results').click()
 page.get_by_text('Summary of invoice',exact=False).wait_for()
 assert 'Invoice' in json.loads(calls[-1][2])['text']
 mode=None
 print(len(calls),'desktop requests checked')
 page.route(BASE+'app',lambda r:r.fulfill(content_type='text/html',body='<div id="lookout" data-uid="me" data-base="'+BASE+'"></div>'))
 page.goto(BASE+'app');page.add_script_tag(path=str(APP/'js/ical.js'));page.add_script_tag(path=str(APP/'js/workspace.js'))
 click('browse');click('tab-tasks');click('syncTasks');click('tab-ai');assert el('provider').input_value()=='Nextcloud Assistant'
 assert not errors,errors
 print('Nextcloud web mode passed')
 # Render the same local document as the native control. Mock only the
 # platform's message transport. Real tokens, providers and mail never load.
 embedded_calls=[]
 from base64 import b64decode,b64encode
 pane=b.new_page()
 pane.set_default_timeout(5000)
 pane.on('pageerror',lambda e:errors.append(str(e)))
 prefs={'enabled':False,'external':False}
 local_rows={}
 def ipc(message):
  packet=json.loads(message)
  req=packet['request'];h=req['headers'];path=h.get('X-Path',req['route']);method=h.get('X-Method','POST')
  data=b64decode(packet['data'])
  embedded_calls.append((method,path,data,h))
  result={}
  if path=='/context':
   result={'pin':'one','id':'one','uid':'me','tab':active,'registry':{'profiles':profiles[:1],'labels':[]},'sources':[],'providers':[],'spaces':[],'base':BASE,'space':'work'}
   if active=='summary':result={'global':'summary','subjects':['Invoice','Sales report']}
   if active in ['search','tasks','contacts','agenda']:
    result={'global':'calendar' if active=='agenda' else active,'autoCalendar':False,'cloud':[],'mail':[{'id':key,'name':key,'space':'work','email':key+'@example.org'} for key in ['Office','Lab']],'spaces':[{'id':'work','name':'Work'}]}
  elif path=='/auto-summary':
   prefs.update(json.loads(data))
   result=prefs
  elif path=='/mail-items':
   item=json.loads(data)
   rows=local_rows.setdefault((item['id'],item['kind']),{})
   if item.get('op')=='save':rows[item['uid']]=item
   if item.get('op')=='delete':rows.pop(item['uid'])
   result=list(rows.values())
  elif path=='/mail-calendar':result={'events':[],'skipped':0}
  elif path=='/local-search':
   v=json.loads(data)
   result=[] if v['query']=='empty' else [{'name':v['id']+' invoice','detail':'June','star':True}]
  elif path=='/result-summary':result={'text':'Invoice digest'}
  elif path=='/ai-route':result={'model':'test','destination':'localhost','external':prefs['external']}
  elif path=='/mail-summary':result={'text':'Selected messages summarised'}
  elif method=='PROPFIND':
   result=dav([('calendars/me/work/','<c:calendar/>')]) if 'calendars/' in path else dav([('addressbooks/users/me/personal/','<a:addressbook/>')])
  elif method=='REPORT':
   result=dav([('calendars/me/work/item.ics','<c:calendar-data>'+ical.format('VEVENT')+'</c:calendar-data>')]) if 'calendars/' in path else dav([('addressbooks/users/me/personal/ada.vcf','<a:address-data>'+card+'</a:address-data>')])
  elif path.startswith('ocs/'):
   v={'email':'me@example.org'}
   if '/room' in path:
    v={'token':'room1','displayName':'Finance'}
    if method=='GET':v=[v]
   if '/chat/' in path:
    v={'message':'Welcome','actorDisplayName':'Ada','timestamp':1700000000,'id':1}
    if method=='GET':v=[v]
    else:v.update(id=2,message=json.loads(data)['message'])
   result={'ocs':{'meta':{'status':'ok'},'data':v}}
  return [packet['id'],200,b64encode((result if isinstance(result,str) else json.dumps(result)).encode()).decode()]
 pane.expose_function('nativeRequest',ipc)
 def launch_tab(name):
  global active
  active=name
  pane.goto('about:blank')
  html='<meta http-equiv="Content-Security-Policy" content="default-src \'none\'; script-src \'nonce-abc123\'; style-src \'unsafe-inline\'; img-src data:; base-uri \'none\'; form-action \'none\'"><style>'+(APP/'css/style.css').read_text()+'</style><main id="lookout" class="embedded"></main>'
  scripts=['window.ipc={postMessage: msg=>msg.startsWith("summary:")?(window.readyStateAI=msg):nativeRequest(msg).then(args=>window.nimbra.reply(...args))}',(APP/'js/ical.js').read_text(),(APP.parents[1]/'src/workspace_ipc.js').read_text(),(APP/'js/workspace.js').read_text()]
  pane.set_content(html+''.join('<script nonce="abc123">'+s+'</script>' for s in scripts))
 def control(k):return pane.locator('#lo-'+k)
 def press(k):control(k).click()
 def approve(accept=True):pane.locator('dialog').get_by_text('Continue' if accept else 'Cancel',exact=True).click()
 launch_tab('calendar')
 control('events').get_by_text('Check in',exact=False).first.wait_for()
 press('pickGuests');control('guestBook').get_by_text('Add',exact=True).click()
 control('delivery').select_option('both')
 pane.get_by_label('Talk ID for Ada',exact=False).fill('ada')
 control('event').fill('Lab meeting')
 press('schedule');approve(False)
 pane.locator("#lo-schedule:enabled").wait_for()
 assert not any(m=='PUT' or '/room' in p for m,p,d,h in embedded_calls)
 press('schedule');approve()
 pane.locator("#lo-schedule:enabled").wait_for()
 assert any(m=='PUT' and b'mailto:ada@example.org' in d and b'/call/room1' in d for m,p,d,h in embedded_calls),control('status').inner_text()
 assert any('/chat/room1' in p and 'Lab meeting' in json.loads(d)['message'] for m,p,d,h in embedded_calls)
 assert any('/room?' in p and json.loads(d)['roomType']==2 for m,p,d,h in embedded_calls)
 control('events').get_by_text('Delete event').click();approve()
 pane.locator("#lo-events .lo-row").wait_for(state="detached")
 assert any(m=='DELETE' and h.get('X-Match')=='"v1"' for m,p,d,h in embedded_calls)
 launch_tab('talk')
 control('history').get_by_text('Welcome').wait_for()
 control('history').get_by_text('Reply').click()
 control('chatText').fill('Hello Ada');press('send')
 control('history').get_by_text('Hello Ada').wait_for()
 assert any('/chat/room1' in p and m=='POST' and json.loads(d).get('replyTo')==1 for m,p,d,h in embedded_calls)
 pane.wait_for_function('()=>window.readyStateAI==="summary:on"')
 for tab,kind in [('agenda','event'),('tasks','task'),('contacts','contact')]:
  launch_tab(tab)
  pane.get_by_role('checkbox',name='Lab',exact=False).uncheck()
  assert pane.get_by_label('All Accounts').evaluate('e=>e.indeterminate')
  assert not pane.get_by_text('New local '+kind+' · Lab').count()
  pane.get_by_text('New local '+kind+' · Office').click()
  pane.locator('dialog input').first.fill('Local item')
  if tab=='agenda':pane.locator('dialog input').last.fill(pane.evaluate('()=>new Date().toISOString().slice(0,16)'))
  if tab=='contacts':pane.locator('dialog input').last.fill('a@example.org')
  pane.get_by_text('Save',exact=True).click()
  pane.locator('article .lo-row strong').get_by_text('Local item').wait_for()
  pane.get_by_label('All Accounts').check()
  pane.get_by_label('All Accounts').uncheck()
  pane.locator('article .lo-row').first.wait_for(state='detached')
  pane.get_by_label('All Accounts').check()
  pane.locator('article .lo-row strong').get_by_text('Local item').wait_for()
  pane.locator('article .lo-row').get_by_text('Delete',exact=True).click();approve()
  pane.locator('article .lo-row strong').get_by_text('Local item').wait_for(state='detached')
 assert not any(p=='/mail-calendar' for m,p,d,h in embedded_calls)
 launch_tab('search')
 query=pane.get_by_role('searchbox')
 query.fill('invoice');query.press('Enter')
 pane.wait_for_function('()=>window.readyStateAI==="summary:on"')
 pane.evaluate('window.nimbra.summarise()');approve()
 pane.get_by_text('Invoice digest',exact=False).wait_for()
 pane.get_by_label('Automatic AI Summary').check()
 pane.get_by_role('checkbox',name='Lab',exact=False).uncheck()
 pane.get_by_text('1 result',exact=False).wait_for()
 payload=json.loads([d for m,p,d,h in embedded_calls if p=='/result-summary'][-1])
 assert payload['automatic'] and 'Lab' not in payload['text']
 prefs['external']=True
 query.fill('new term');query.press('Enter')
 pane.locator('dialog').get_by_text('External processing',exact=False).wait_for()
 approve(False)
 query.fill('empty');query.press('Enter')
 pane.wait_for_function('()=>window.readyStateAI==="summary:off"')
 assert len([p for m,p,d,h in embedded_calls if p=='/result-summary'])==2
 prefs['external']=False
 launch_tab('summary')
 pane.get_by_text('Summarise selected mail').click();approve()
 pane.get_by_text('Selected messages summarised').wait_for()
 assert not errors,errors
 print('Embedded calendar, invitation, Talk and summary tests passed')
 b.close()
