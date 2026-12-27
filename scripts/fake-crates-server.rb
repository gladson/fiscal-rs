# Registro falso: aceita uploads e serve o índice esparso até ser encerrado.
#   FAIL_CODE     responde esse status a todo upload
#   LIMIT_AFTER   responde 429 + Retry-After uma vez, após N uploads aceitos
#   INDEX_LAG     consultas ao índice que ainda não veem um crate recém-publicado
#   SEED_INDEX    arquivo JSON {"nome": {"vers": ..., "cksum": ...}} já publicado
require 'socket'
require 'digest'
require 'json'
require 'time'
port_file, digest_file = ARGV
fail_code = ENV['FAIL_CODE']
limit_after = ENV['LIMIT_AFTER']&.to_i
lag = ENV.fetch('INDEX_LAG', '0').to_i
published = ENV['SEED_INDEX'] ? JSON.parse(File.read(ENV['SEED_INDEX'])) : {}
published.each_value { |v| v['lag'] = 0 }
accepted = 0
server = TCPServer.new('127.0.0.1', 0)
File.write(port_file, server.addr[1])
reply = lambda do |socket, code, body, extra = ''|
  socket.write("HTTP/1.1 #{code} Test\r\nContent-Length: #{body.bytesize}\r\nConnection: close\r\n#{extra}\r\n#{body}")
  socket.close
end
loop do
  socket = server.accept
  headers = {}
  request = socket.gets
  while (line = socket.gets)
    break if line == "\r\n"
    k, v = line.split(':', 2); headers[k.downcase] = v.to_s.strip
  end
  if headers['user-agent'].to_s.empty? || headers['user-agent'].start_with?('curl/')
    socket.read(headers['content-length'].to_i)
    next reply.call(socket, 403, 'user agent refused')
  end
  if request.start_with?('GET /')
    name = request.split[1].split('/').last
    crate = published[name]
    visible = crate && crate['lag'] <= 0
    crate['lag'] -= 1 if crate
    next visible ? reply.call(socket, 200, JSON.generate(name: name, vers: crate['vers'], cksum: crate['cksum']) + "\n") : reply.call(socket, 404, '')
  end
  body = socket.read(headers.fetch('content-length').to_i)
  raise 'wrong method' unless request.start_with?('PUT /api/v1/crates/new ')
  raise 'wrong content type' unless headers['content-type'] == 'application/octet-stream'
  raise 'missing accept' unless headers['accept'] == 'application/json'
  raise 'missing authorization' unless headers['authorization'] == 'Bearer test-token'
  meta_len = body.byteslice(0, 4).unpack1('V')
  metadata = JSON.parse(body.byteslice(4, meta_len))
  raise 'invalid metadata' unless metadata['name'] && metadata['vers']
  crate_len_offset = 4 + meta_len
  crate_len = body.byteslice(crate_len_offset, 4).unpack1('V')
  payload = body.byteslice(crate_len_offset + 4, crate_len)
  raise 'framing length mismatch' unless payload.bytesize == crate_len
  next reply.call(socket, fail_code, '{}') if fail_code
  if limit_after && accepted >= limit_after
    limit_after = nil
    next reply.call(socket, 429, '{}', "Retry-After: #{(Time.now + 2).httpdate}\r\n")
  end
  missing = metadata.fetch('deps', []).map { |d| d['name'] }.find { |n| n.start_with?('fiscalbr') && !published.key?(n) }
  next reply.call(socket, 400, "no known crate named `#{missing}`") if missing
  next reply.call(socket, 400, 'already uploaded') if published.dig(metadata['name'], 'vers') == metadata['vers']
  digest = Digest::SHA256.hexdigest(payload)
  published[metadata['name']] = { 'vers' => metadata['vers'], 'cksum' => digest, 'lag' => lag }
  accepted += 1
  File.open(digest_file, 'a') { |f| f.puts digest }
  reply.call(socket, 200, '{}')
end
