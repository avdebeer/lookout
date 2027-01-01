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
 return '<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:a="urn:ietf:params:xml:ns:carddav">'+''.join('<d:response><d:href>/group/remote.php/dav/'+p+'</d:href><d:propstat><d:prop><d:getetag>"v1"</d:getetag>'+s+'</d:prop></d:propstat></d:response>' for p,s in rows)+'</d:multistatus>'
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
 if method=='PROPFIND':
  if 'addressbooks/' in path:rows=[('addressbooks/users/me/personal/','<a:addressbook/>')]
  elif 'calendars/' in path:rows=[('calendars/me/work/','<c:calendar/>')]
  else:rows=[('files/me/','<d:collection/>'),('files/me/Test%20file.pdf','')]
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
 click('browse');action('filesList','Select');click('attach');click('share');action('result','Insert in draft');click('listShares');action('shares','Revoke');click('upload');click('archive');click('sendLink')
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
 print(len(calls),'desktop requests checked')
 page.route(BASE+'app',lambda r:r.fulfill(content_type='text/html',body='<div id="lookout" data-uid="me" data-base="'+BASE+'"></div>'))
 page.goto(BASE+'app');page.add_script_tag(path=str(APP/'js/ical.js'));page.add_script_tag(path=str(APP/'js/workspace.js'))
 click('browse');click('tab-tasks');click('syncTasks');click('tab-ai');assert el('provider').input_value()=='Nextcloud Assistant'
 assert not errors,errors
 print('Nextcloud web mode passed')
 b.close()
