import sqlite3,random,sys,os
root=sys.argv[1]
os.makedirs(root+'/uploads',exist_ok=True)
from PIL import Image,ImageFilter
import numpy as np
random.seed(3);rng=np.random.default_rng(3)
for i in range(14):
    a=rng.integers(0,255,(10,16,3),dtype=np.uint8)
    Image.fromarray(a).resize((1600,1000),3).save(f'{root}/uploads/ph{i}.jpg',quality=85)
c=sqlite3.connect(root+'/order-studio.db')
for t in('board_cards','board_lists','boards','notes','tasks','projects','clients'): 
    if t in('notes','tasks','projects','clients'): c.execute(f'delete from {t}')
W='Lumina Kinetic Stellar Orbit Nova Atlas Vertex Pixel Mosaic Harbor Studio Brand Video Logo Motion Website'.split()
for i in range(1,16):
    c.execute("insert into clients(id,full_name,company_name,phone,email,status,photo_url) values(?,?,?,?,?,?,?)",(i,f'{random.choice(W)} Client {i}',random.choice(W)+' Co','+216 20 000 0%02d'%i,f'c{i}@x.tn','Active' if i<12 else 'Archived',f'/uploads/ph{i%14}.jpg' if i%2 else None))
for i in range(1,51):
    c.execute("insert into projects(id,client_id,title,description,type,price,start_date,deadline,status,image_url,priority) values(?,?,?,?,?,?,?,?,?,?,?)",(i,random.randint(1,15),' '.join(random.sample(W,3)),'Complete visual overhaul with palette and guidelines.',random.choice(['Graphic Design','Motion Design','UI/UX Design','AI Video Generation']),random.randint(3,40)*100,'2026-11-%02d'%(i%28+1),'2026-12-%02d'%(i%30+1),random.choice(['Active']*3+['Completed','Postponed','Inactive']),f'/uploads/ph{i%14}.jpg' if i%2 else None,random.choice(['High','Medium','Low'])))
for i in range(1,119):
    c.execute("insert into tasks(id,project_id,title,due_date,completed,priority) values(?,?,?,?,?,?)",(i,random.randint(1,50),' '.join(random.sample(W,2)),'2026-12-%02d'%(i%30+1),int(i%3==0),random.choice(['High','Medium','Low'])))
for i in range(1,25):
    c.execute("insert into notes(content,color,important,pinned,tags) values(?,?,?,?,?)",(' '.join(random.sample(W,8)),random.choice(['yellow','green','blue','default']),i%3==0,i%5==0,'[{"kind":"client","id":%d}]'%random.randint(1,15)))
c.commit()
