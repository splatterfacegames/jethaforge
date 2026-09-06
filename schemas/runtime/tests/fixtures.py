"""Shape fixtures only. Domain tests must use real content digests."""
import json
import sys
from pathlib import Path
ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / 'packages/workers/python'), str(ROOT / 'packages/contracts/python')]
from tools_frontend_worker.generated.codec import runtime_codec


def fixtures():
    digest = '0' * 64
    binding = runtime_codec.payload('WorkerPing', {'nonce': 'fixture-parameters'})
    executor = dict(executor_id='fixture.executor', executor_version='1', bundle_sha256=digest,
                    catalog_revision=binding['catalog_revision'], kind=binding['kind'],
                    input_descriptor=binding['descriptor_sha256'], result_descriptor=binding['descriptor_sha256'])
    fence = dict(namespace='fixture', job_id='fixture-job', attempt_id='fixture-attempt',
                 generation='9007199254740993', controller_epoch='1', launch_id='fixture-launch')
    budget = dict(wall_time_ms='1000', process_memory_bytes='1048576', scratch_bytes='1048576', output_bytes='1048576', output_count=1, max_processes=1)
    source = dict(namespace='fixture', resource='source', revision='rev-1', snapshot_sha256=digest)
    start = dict(request_id='start-1', **fence, executor=executor, sources=[source], artifacts=[], input_tokens=[], parameters=binding, budget=budget)
    limits = dict(frame_bytes=1048576, chunk_bytes=4194304, queue_frames=8, heartbeat_interval_ms='2000', heartbeat_timeout_ms='10000')
    return {
        'WorkerFrame': runtime_codec.frame('WorkerStart', start, 'fixture-session', '18446744073709551615', request_id='start-1'),
        'WorkerStart': start,
        'WorkerCompleted': dict(fence=fence, result=binding, outputs=[], dependencies=[]),
        'WorkerProgress': dict(fence=fence, stage_id='fixture-stage', completed='0', total='9007199254740993', fraction=0),
        'JobView': dict(namespace='fixture', job_id='fixture-job', revision='job-rev-1', sequence='18446744073709551615', current_attempt_id='fixture-attempt', generation='9007199254740993', desired=0, observation=0, cleanup=0),
        'AttemptView': dict(fence=fence | {'controller_epoch': '0', 'launch_id': 'launch:fixture-attempt'}, observation=0, cleanup=0),
        'BeginUpload': dict(namespace='fixture', upload_id='fixture-upload', declared_bytes='9007199254740993', maximum_bytes='18446744073709551615', original_name='fixture.pdf', declared_media_type='application/pdf'),
        'UploadView': dict(upload_id='fixture-upload', offset='9007199254740993'),
        'SealUpload': dict(namespace='fixture', upload_id='fixture-upload', artifact_id='fixture-artifact'),
        'ArtifactRead': dict(key=dict(namespace='fixture', artifact_id='fixture-artifact'), offset='9007199254740993', count=4194304),
        'ArtifactDescriptor': dict(key=dict(namespace='fixture', artifact_id='fixture-artifact'), blob=dict(sha256=digest, byte_count='9007199254740993'), declared_media_type='application/pdf'),
        'RuntimeEvent': dict(stream='tools.runtime/v1', cursor='18446744073709551615', namespace='fixture', job_id='fixture-job', job_revision='job-rev-1', job_sequence='9007199254740993', attempt_id='fixture-attempt', kind='fixture.event/v1', details=binding),
        'CancelJob': dict(job_id='fixture-job', attempt_id='fixture-attempt', generation='9007199254740993'),
        'RetryJob': dict(job_id='fixture-job', prior_attempt_id='fixture-attempt', generation='9007199254740993'),
        'WorkerHello': dict(versions=[1], host_nonce='host-nonce', executor=executor, limits=limits, capabilities=['progress']),
        'WorkerReady': dict(selected_version=1, host_nonce='host-nonce', executor=executor, limits=limits, capabilities=['progress']),
        'WorkerPing': dict(nonce='fixture-ping', fence=fence),
        'WorkerPong': dict(nonce='fixture-ping', fence=fence),
        'WorkerCancel': dict(fence=fence, control_operation_id='fixture-cancel'),
        'WorkerFailed': dict(fence=fence, code='FIXTURE_FAILED', detail='fixture failure', outputs=[]),
        'WorkerCancelled': dict(fence=fence, code='FIXTURE_CANCELLED', detail='fixture cancellation', outputs=[]),
        'BundleManifest': dict(schema='tools.worker-bundle/v1', platform='windows-x86_64', python_version='3.11.9', files=[dict(path='fixture.bin', sha256=digest, byte_count='9007199254740993')], dependencies=[]),
    }


if __name__ == '__main__':
    target = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent / 'fixtures.json'
    target.write_text(json.dumps(fixtures(), indent=2) + '\n')
