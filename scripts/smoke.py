import json,subprocess,sys,tempfile
from pathlib import Path
sys.path.insert(0,'target/sdk-test/python')
from zkorchid import Client
binary=Path('target/release/zkorchid').resolve()
z=Client(str(binary))
source=Path('examples/threshold.zko').read_text()
proof=z.prove(source,price=12,count=4,minimum=48)
assert z.verify(proof,source) and proof['result']==1
proof['result']=0
assert not z.verify(proof,source)
with tempfile.TemporaryDirectory(dir='target') as temp:
    def cli(*args,stdin='',success=True):
        result=subprocess.run([binary,*args],cwd=temp,input=stdin,capture_output=True,text=True)
        assert (result.returncode==0)==success, result.stderr
        return result.stdout
    cli('new','checkout')
    cli('test','checkout/main.zko','checkout/tests.json')
    root=Path(temp)
    (root/'math.zko').write_text('fn twice(x:u16){return x*2;}')
    packed=cli('pack','fees','1.0.0','math.zko')
    (root/'fees.json').write_text(packed)
    cli('add','fees.json')
    cli('add','fees.json',success=False)
    (root/'price.zko').write_text('import fees;\nprivate cost: u16; reveal twice(cost);')
    assert json.loads(cli('run','price.zko',stdin='{"cost":3}'))['result']==6
    (root/'modules/fees.json').write_text(packed.replace('x*2','x*3'))
    cli('check','price.zko',success=False)
    cli('remove','fees')
    cli('check','price.zko',success=False)
print('Package integrity, project and Python checks passed.')
