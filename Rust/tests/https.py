"""Serveur HTTPS de recette, Linux. Port local aléatoire et certificats éphémères."""
from datetime import datetime, timedelta, timezone
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
import ssl
import sys
import threading
from urllib.parse import parse_qs, urlsplit

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization as ser
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.x509.oid import ExtendedKeyUsageOID, NameOID


def subject(name):
    return x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, name)])


ca_key = ec.generate_private_key(ec.SECP256R1())
issuer = subject('WAPTEXT recette locale')
pem = ser.Encoding.PEM


def certificate(name, public_key, purpose=None):
    now = datetime.now(timezone.utc)
    cert = (x509.CertificateBuilder().subject_name(name).issuer_name(issuer)
            .public_key(public_key).serial_number(x509.random_serial_number())
            .not_valid_before(now - timedelta(minutes=1))
            .not_valid_after(now + timedelta(minutes=15))
            .add_extension(x509.BasicConstraints(ca=purpose is None, path_length=None), True))
    if purpose is not None:
        cert = cert.add_extension(x509.ExtendedKeyUsage([purpose]), False)
    if purpose == ExtendedKeyUsageOID.SERVER_AUTH:
        cert = cert.add_extension(x509.SubjectAlternativeName([x509.DNSName('localhost')]), False)
    return cert.sign(ca_key, hashes.SHA256())


ca = certificate(issuer, ca_key.public_key()).public_bytes(pem)
server_key = ec.generate_private_key(ec.SECP256R1())
server_cert = certificate(subject('localhost'), server_key.public_key(), ExtendedKeyUsageOID.SERVER_AUTH)
ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
ctx.verify_mode = ssl.CERT_OPTIONAL  # Le certificat temporaire est remis au login.
ctx.load_verify_locations(cadata=ca.decode('ascii'))
# SSLContext attend un chemin. Ce descripteur Linux réside en mémoire.
with os.fdopen(os.memfd_create('waptext-https-test'), 'wb') as bundle:
    bundle.write(server_key.private_bytes(pem, ser.PrivateFormat.PKCS8, ser.NoEncryption()))
    bundle.write(server_cert.public_bytes(pem))
    bundle.flush()
    ctx.load_cert_chain('/proc/self/fd/%s' % bundle.fileno())

sessions = {}
events = []
mode = sys.argv[1]
accounts = [{
    'id': 42, 'username': 'lise', '_waptusers_name': 'lise', '_waptusers_id': 9,
    'created_by': 'pilote', 'created_on': '2025-01-01 10:11:12',
    'acls': {'view': True, 'edit_group_package': ['exemple-*']},
    '_waptusers_user_certificate': None, '_waptusers_user_fingerprint': None,
    '_waptusers_user_fingerprint_sha1': None, '_has_otp': 0
}]
deployment = 'Profil recette W11'
image = 'ISO recette 11'
devices = [{
    'id': 501, 'hostname': 'PC-0001', 'uuid': '00000000-0000-4000-8000-000000000001',
    'mac_addresses': '02:00:11:22:00:01', 'waiting_to_deploy': False,
    'deploy_config_name': None, 'product_key': 'MARQUEUR-INTERNE', 'djoin': 'MARQUEUR-INTERNE'
}]


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def send(self, code, result=None, cookie=None):
        data = json.dumps({'success': code == 200, 'result': result,
                           'msg': 'MARQUEUR-INTERNE'}).encode('utf-8')
        self.send_response(code)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(data)))
        if code == 302:
            self.send_header('Location', '/api/v3/ping?redirect=1')
        if cookie:
            self.send_header('Set-Cookie', 'inutile=ignore; Path=/; Secure')
            self.send_header('Set-Cookie', cookie + '; Path=/; HttpOnly; Secure; SameSite=Lax')
        self.end_headers()
        self.wfile.write(data)

    def json_body(self):
        bound = 1024 * 1024
        if self.headers.get('Transfer-Encoding', '').lower() == 'chunked':
            chunks = []
            while True:
                size = int(self.rfile.readline(128).strip(), 16)
                if size == 0:
                    self.rfile.readline(128)
                    return json.loads(b''.join(chunks))
                assert 0 < size <= bound
                bound -= size
                chunks.append(self.rfile.read(size))
                assert self.rfile.read(2) == b'\r\n'
        size = int(self.headers['Content-Length'])
        assert 0 < size <= bound
        return json.loads(self.rfile.read(size))

    def login(self):
        body = self.json_body()
        assert self.headers.get('Cookie') is None
        assert not self.connection.getpeercert(binary_form=True)
        assert body['user'] == 'pilote' and body['password'] == 'essai'
        assert body['get_token'] is False
        csr = x509.load_pem_x509_csr(body['client_csr'].encode('ascii'))
        assert csr.is_signature_valid and csr.subject == subject('pilote')
        events.append('login')
        if mode == 'login401':
            return self.send(401)
        cert = certificate(csr.subject, csr.public_key(), ExtendedKeyUsageOID.CLIENT_AUTH)
        cookie = 'session=.fictive.%s' % len(events)
        sessions[cert.public_bytes(ser.Encoding.DER)] = cookie
        return self.send(200, {
            'version': {'newer': '2.7.0.18888', 'controller': '2.6.1'}.get(mode, '2.6.1.17765'),
            'auth_result': {'user': 'pilote', 'auth_method': 'passwd'},
            'user_acls': {'admin': True}, 'edition': 'enterprise',
            'client_certificate': (cert.public_bytes(pem) + ca).decode('ascii'),
        }, cookie)

    def save_imaging(self):
        # La première machine possède déjà une fiche. Les 1 999 autres
        # doivent être créées sans modifier les attributs des fiches existantes.
        patches = self.json_body()
        assert len(patches) == 2000
        schedule = not devices[0]['waiting_to_deploy']
        assert len(devices) == (1 if schedule else 2000)
        ack = {}
        for i, patch in enumerate(patches, 1):
            server_id = 500 + i
            expected = {'id': server_id, 'waiting_to_deploy': schedule}
            if schedule:
                expected['deploy_config_name'] = deployment
                if i > 1:
                    expected.update(id=-i, hostname='PC-%04d' % i,
                                    uuid='00000000-0000-4000-8000-%012d' % i,
                                    mac_addresses='02:00:11:22:%02x:%02x' % divmod(i, 256))
            assert patch == expected
            ack[str(patch['id'])] = server_id
            if patch['id'] < 0:
                devices.append({**patch, 'id': server_id})
            else:
                assert devices[i - 1]['id'] == server_id
                devices[i - 1].update(patch)
        assert devices[0]['product_key'] == devices[0]['djoin'] == 'MARQUEUR-INTERNE'
        assert all(h['deploy_config_name'] == deployment and h['waiting_to_deploy'] is schedule
                   for h in devices)
        events.append('schedule' if schedule else 'cancel')
        return self.send(200, ack)

    def route(self):
        url = urlsplit(self.path)
        if self.command == 'POST' and url.path == '/api/v3/login':
            return self.login()
        peer = self.connection.getpeercert(binary_form=True)
        # Exiger le certificat exact du CSR et le cookie propre à cette session.
        assert peer in sessions and self.headers.get_all('Cookie') == [sessions[peer]]
        assert self.headers.get('Authorization') is None
        query = parse_qs(url.query)
        if self.command == 'POST' and url.path == '/api/v3/logout':
            events.append('logout')
            del sessions[peer]
            return self.send(200, {})
        if self.command == 'GET' and url.path == '/api/v1/hosts':
            if 'status' in query:
                code = int(query['status'][0])
                assert code in (302, 401, 403, 429)
                events.append(str(code))
                return self.send(code)
            if mode == 'controller':
                assert int(query['limit'][0]) >= 2000
                assert 'mac_addresses' in query['columns'][0]
            else:
                assert query == {'limit': ['2000']}
            events.append('hosts')
            sessions[peer] += '.renouvelee'
            hosts = [{'computer_name': 'PC-%04d' % i,
                      'computer_fqdn': 'pc-%04d.exemple.invalid' % i,
                      'uuid': '00000000-0000-4000-8000-%012d' % i,
                      'host_status': 'OK' if i < 2000 else 'ERROR',
                      'mac_addresses': ['02:00:11:22:%02x:%02x' % divmod(i, 256)],
                      'connected_users': ['Équipe recette'],
                      'extra': 'MARQUEUR-INTERNE'} for i in range(1, 2001)]
            return self.send(200, hosts, sessions[peer])
        if self.command == 'GET' and url.path == '/api/v3/get_host_deploy':
            assert query == {'limit': ['10000']}
            events.append('devices')
            return self.send(200, devices)
        if self.command == 'GET' and url.path == '/api/v3/get_deploy_config':
            events.append('configs')
            return self.send(200, [{'id': 7, 'name': deployment, 'iso_config_name': image,
                                    'isoconfig_name': image, 'xml_conf': 'MARQUEUR-INTERNE',
                                    'script_postinstall': 'MARQUEUR-INTERNE'}])
        if self.command == 'GET' and url.path == '/api/v3/get_iso_config':
            events.append('iso')
            return self.send(200, [{'name': image, 'file_exists': 'true', 'hash': 'MARQUEUR-INTERNE'}])
        if self.command == 'POST' and url.path == '/api/v3/save_host_deploy':
            return self.save_imaging()
        if url.path == '/api/v3/users_acls':
            if self.command == 'GET':
                events.append('acls')
                return self.send(200, accounts)
            patch, = self.json_body()
            assert patch['_update_status'] == 1 and patch['id'] == 42
            assert patch['username'] == 'lise' and patch['updated_by'] == 'pilote'
            assert patch['acls'] == {**accounts[0]['acls'], 'run_report': True}
            events.append('post')
            accounts[0]['acls'] = patch['acls']
            return self.send(200, {'42': 1})
        raise AssertionError('Route ou redirection inattendue')

    def do_GET(self):
        try:
            self.route()
        except Exception:
            events.append('erreur')
            self.send(500)
            raise

    do_POST = do_GET


with HTTPServer(('127.0.0.1', 0), Handler) as server:
    server.socket = ctx.wrap_socket(server.socket, server_side=True)
    thread = threading.Thread(target=server.serve_forever, kwargs={'poll_interval': .03}, daemon=True)
    thread.start()
    print(json.dumps({'port': server.server_port, 'ca': ca.decode('ascii')}), flush=True)
    sys.stdin.buffer.read(1)  # EOF dès que le parent se termine.
    server.shutdown()
    thread.join(timeout=3)
    print(json.dumps(events), flush=True)
