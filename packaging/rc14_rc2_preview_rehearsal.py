"""RC2-only rehearsal using the unchanged stable updater apply and DB checks."""
import json, os, sys, re
from pathlib import Path
from stable_upgrade_rehearsal import need, candidate_state, run_one, CHECKS
VERSION='1.0.0-rc.2'
OLD='0.6.0-rc.14'
OLD_SHA='dbdb8b05974204604f5c7c100f29d003678fe990'
def main():
    need(os.name=='nt' and os.environ.get('GITHUB_ACTIONS')=='true' and os.environ.get('RUNNER_ENVIRONMENT')=='github-hosted' and __debug__,'Disposable hosted Windows only')
    need(len(sys.argv)==6,'Explicit candidate, prior, report, source and pin required')
    candidate, prior, report=map(lambda p: Path(p).resolve(),sys.argv[1:4])
    source=sys.argv[4];pin=json.loads(sys.argv[5]);runner=Path(os.environ['RUNNER_TEMP']).resolve()
    need(re.fullmatch('[a-f0-9]{40}',source) and re.fullmatch('[a-f0-9]{40}',os.environ.get('GITHUB_SHA','')),'Exact candidate and controller source required')
    need(prior.is_relative_to(runner) and prior.name.startswith('nexora-rc14-rc2-upgrade-') and not candidate.is_relative_to(prior) and not prior.is_relative_to(candidate),'Invalid disposable scope')
    need(pin['source_sha']==OLD_SHA and pin['ref_sha']==OLD_SHA and pin['schema']==21 and pin['release_id']==496537263,'Wrong prior')
    state=candidate_state(candidate)
    result=run_one(prior/('published-'+OLD),candidate,prior/('test-'+OLD),OLD,pin,VERSION,state)
    need(result['checks']==dict.fromkeys(CHECKS,True),'Incomplete RC14 proof')
    report.parent.mkdir(parents=True,exist_ok=True)
    with report.open('x',encoding='utf-8') as out:
        json.dump({'schema':1,'source_sha':source,'controller_sha':os.environ['GITHUB_SHA'],'version':VERSION,'candidate':state,'legacy':{OLD:result},'host':'github-hosted-windows','status':'verified'},out,indent=2)
        out.write('\n')
if __name__=='__main__':main()
