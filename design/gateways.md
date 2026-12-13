# Gateways

In UDP-less environments (like web browsers, virtual machines, containers and firewalled networks) clients need to rely on a remote server that can forward their [PUT](#PUT) and [GET](#GET) messages.

## API

Public gateways need to setup cors headers.

### PUT 

#### Request

```
PUT /:npub HTTP/2
Access-Control-Allow-Origin: *
Access-Control-Allow-Methods: GET, PUT, OPTIONS

<body>
```

#### Response

```
HTTP/2 204 NO CONTENT
Access-Control-Allow-Origin: *
Access-Control-Allow-Methods: GET, PUT, OPTIONS	
Access-Control-Expose-Headers: Pakrr-Dht-Stored-Nodes
Pakrr-Dht-Stored-Nodes: 8
```

Body is described at [Payload](#Payload) encoding section.

`Pakrr-Dht-Stored-Nodes` tells clients how many DHT nodes acknowledged storing the packet.

On receiving a PUT request, the gateway server should:
1. Reconstruct the NIP-01 signing event `[0, "<public-key-hex>", seq, 20007, [], "<base64 v>"]` from the path public key, timestamp, and DNS packet.
2. Verify that the `sig` matches the reconstructed event, if it is invalid, return a `400 Bad Request` response.
3. Perform the DHT Put request using the [BEP44](https://www.bittorrent.org/beps/bep_0044.html) mutable-item message format.
4. If the DHT request is successful, return a `204 No Content` response with `Pakrr-Dht-Stored-Nodes` set to the number of DHT nodes that acknowledged storing the packet, otherwise if any error occurred return a `500 Internal Server Error` response.

#### Errors

- `400 Bad Request` if the public key in the path is invalid, or the payload has invalid signature, or DNS packet.
- `409 Conflict` if the timestamp is older than what the server or the DHT network already seen (equivalent to error code `302` in `BEP0044`).
- `413 Payload Too Large` if the payload is larger than 1072 bytes.
- `429 Too Many Requests` if the server is rate limiting requests from the same IP.

### GET

#### Request

```
GET /:npub HTTP/2
If-Modified-Since: Fri, 18 Oct 2024 13:24:21 GMT
```

#### Response

```
HTTP/2 200 OK
Access-Control-Allow-Origin: *
Access-Control-Allow-Methods: GET, PUT, OPTIONS
Content-Type: application/pakrr.org/gateways#payload
Cache-Control: public, max-age=300

Last-Modified: Fri, 18 Oct 2024 13:24:21 GMT
Memento-Datetime: Fri, 8 May 2026 04:21:21 GMT

<body>
```

`Cache-Control` header would help browsers reduce their reliance on the gateway, the `max-age` should be set to be the minimum `ttl` in the resource records in the packet or some minimum ttl chosen by the gateway.
`If-Modified-Since` can be sent by the client to avoid downloading packets they already have, when the gateway responds with `304 Not Modified`.

`Memento-Datetime` will tell you when the packet was last observed on the DHT network.

For timestamps beyond year 9999, the Rust implementation clamps
`Memento-Datetime` and `If-Modified-Since` to `Fri, 31 Dec 9999 23:59:59 GMT`.
It omits `Last-Modified` to avoid giving distinct out-of-range packet versions
the same HTTP cache validator. The packet retains its full timestamp, and the
client still checks that a returned packet is newer than the requested
timestamp. The client ignores `Memento-Datetime` values in the future.

Body is described at [Payload](#Payload) encoding section.

On receiving a GET request, the gateway server should:
1. Perform a DHT mutable GET query using the [BEP44](https://www.bittorrent.org/beps/bep_0044.html) message format.
2. Concat the `sig`, big-endian encoded `seq`, and `v`.
3. If no records were found, respond with `404 Not Found`. 

#### Errors

- `400 Bad Request` if the public key in the path is invalid.
- `404 Not Found` if the packet is not found.

## Payload

Gateway payload is a subset of the [Canonical encoding](./base.md#Encoding), omitting the leading public key:

```abnf
GatewayPayload = signature timestamp dns-packet

signature   = 64 OCTET ; BIP340 Schnorr signature over the reconstructed signing event
timestamp   =  8 OCTET ; big-endian UNIX timestamp in microseconds
dns-packet  =  * OCTET ; compressed encoded DNS answer packet, less than 1000 bytes
```
