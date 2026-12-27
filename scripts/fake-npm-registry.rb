# Registro npm falso: aceita publicações e serve os packuments. Encerra após
# COUNT uploads, ou nunca se COUNT for omitido.
#   VISIBLE_AFTER  segundos até um pacote aceito aparecer (padrão 0)
#   SEED_NPM       arquivo JSON {"nome": {"versão": "integridade"}} já publicado
require 'socket'
require 'json'
require 'base64'
require 'digest'
require 'cgi'
port_file, digest_file, count = ARGV
visible_after = ENV.fetch('VISIBLE_AFTER', '0').to_f
published = Hash.new { |h, k| h[k] = {} }
JSON.parse(File.read(ENV['SEED_NPM'])).each { |n, vs| vs.each { |v, i| published[n][v] = { integrity: i, at: Time.now } } } if ENV['SEED_NPM']
server = TCPServer.new('127.0.0.1', 0); File.write(port_file, server.addr[1])
reply = lambda do |s, code, doc|
  body = JSON.generate(doc)
  s.write("HTTP/1.1 #{code} Test\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: #{body.bytesize}\r\n\r\n#{body}")
  s.close
end
uploads = 0
while count.nil? || uploads < count.to_i
  s = server.accept; request = s.gets
  headers = {}; while (line = s.gets); break if line == "\r\n"; k,v=line.split(':',2); headers[k.downcase]=v.to_s.strip; end
  name = CGI.unescape(request.split[1].split('?').first.delete_prefix('/'))
  if request.start_with?('GET ')
    visible = published.fetch(name, {}).select { |_, v| Time.now - v[:at] >= visible_after }
    next reply.call(s, 404, {}) if visible.empty?
    next reply.call(s, 200, name: name, 'dist-tags': { latest: visible.keys.last },
      versions: visible.to_h { |v, d| [v, { name: name, version: v, dist: { integrity: d[:integrity] } }] },
      time: visible.to_h { |v, d| [v, d[:at].to_s] }.merge(created: 'x', modified: 'x'))
  end
  body = if headers['transfer-encoding'].to_s.include?('chunked')
    chunks = +''
    loop do
      size = s.gets.to_i(16); break if size == 0
      chunks << s.read(size); s.read(2)
    end
    chunks
  else
    s.read(headers.fetch('content-length').to_i)
  end
  raise 'not PUT' unless request.start_with?('PUT ')
  doc=JSON.parse(body); attachment=doc.fetch('_attachments').values.first; bytes=Base64.decode64(attachment.fetch('data'))
  version = doc.fetch('versions').keys.first
  next reply.call(s, 403, error: "You cannot publish over the previously published versions: #{version}.") if published[name].key?(version)
  published[name][version] = { integrity: "sha512-#{Digest::SHA512.base64digest(bytes)}", at: Time.now }
  File.open(digest_file,'a'){|f| f.puts Digest::SHA256.hexdigest(bytes)}
  uploads += 1
  reply.call(s, 201, {})
end
server.close
