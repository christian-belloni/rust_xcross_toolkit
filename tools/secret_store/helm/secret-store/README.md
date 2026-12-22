# secret-store Helm chart

Deploys the secret store server. TLS is terminated by the ingress or a proxy;
the server speaks plain HTTP.

```sh
helm install secret-store tools/secret_store/helm/secret-store \
  -n secrets --create-namespace
```

The chart pulls the image published by the release workflow
(`ghcr.io/christian-belloni/rust_xcross_toolkit/secret-store:v<appVersion>`).
If the GHCR package is private, add an `imagePullSecret`. To use a locally built
image instead:

```sh
docker build -f tools/secret_store/Dockerfile -t secret-store:latest .
# kind/minikube: load it into the cluster
helm install secret-store tools/secret_store/helm/secret-store \
  --set image.repository=secret-store --set image.tag=latest
```

## Configuration

By default the chart renders `config.json` into a ConfigMap from `config.*`.
For Postgres or S3, where the settings carry credentials, point
`existingConfigSecret` at a Secret with a `config.json` key instead:

```sh
kubectl -n secrets create secret generic secret-store-config \
  --from-file=config.json=config.json
```

```yaml
existingConfigSecret: secret-store-config
persistence:
  enabled: false          # only the redb database needs the volume
```

Cloud credentials can also come from the environment:

```yaml
extraEnv:
  - name: AWS_ACCESS_KEY_ID
    valueFrom:
      secretKeyRef: { name: aws, key: access-key-id }
  - name: AWS_SECRET_ACCESS_KEY
    valueFrom:
      secretKeyRef: { name: aws, key: secret-access-key }
```

### S3 storage

```yaml
config:
  storage: s3://my-secret-store/blobs
  database: postgres://secret_store@db.example.com/secrets
persistence:
  enabled: false
extraEnv:
  - name: AWS_REGION
    value: eu-west-1
```

The bucket holds ciphertext blobs only. On EKS, prefer IAM Roles for Service
Accounts and annotate the service account instead of shipping keys:

```yaml
serviceAccount:
  annotations:
    eks.amazonaws.com/role-arn: arn:aws:iam::123456789012:role/secret-store
```

## Values

| Key | Default | Description |
| :-- | :-- | :-- |
| `image.repository` | `ghcr.io/christian-belloni/rust_xcross_toolkit/secret-store` | Image repository |
| `image.tag` | `""` | Image tag; empty uses `v<appVersion>` |
| `image.pullPolicy` | `IfNotPresent` | Pull policy |
| `imagePullSecrets` | `[]` | Pull secrets |
| `replicaCount` | `1` | Replicas; keep 1 with the embedded database and RWO volume |
| `strategy` | `""` | Empty picks `Recreate` with a volume, `RollingUpdate` otherwise |
| `config.listen` | `0.0.0.0:8080` | Server address |
| `config.database` | `/var/lib/secret-store/secret_store.db` | redb path or `postgres://` URL |
| `config.storage` | `/var/lib/secret-store/secrets` | Directory or `s3://bucket/prefix` |
| `config.baseUrl` | `https://secrets.example.com` | Public URL |
| `config.trustForwardedFor` | `false` | Trust `X-Forwarded-For` behind a proxy |
| `existingConfigSecret` | `""` | Secret holding `config.json` instead of the ConfigMap |
| `existingConfigSecretKey` | `config.json` | Key in that Secret |
| `persistence.enabled` | `true` | Create a PVC |
| `persistence.existingClaim` | `""` | Use an existing claim |
| `persistence.size` | `1Gi` | Requested storage |
| `service.type` | `ClusterIP` | Service type |
| `service.port` | `80` | Service port (container: 8080) |
| `ingress.enabled` | `false` | Create an Ingress |
| `ingress.host` | `secrets.example.com` | Ingress host |
| `ingress.tls` | `[]` | Ingress TLS blocks |
| `serviceAccount.create` | `true` | Create a service account |
| `serviceAccount.annotations` | `{}` | For IRSA/workload identity |
| `resources` | `{}` | Requests and limits |
| `extraEnv`, `extraEnvFrom` | `[]` | Credential environment |
| `livenessProbe`, `readinessProbe` | HTTP `/healthz` | Probes |

Probes hit `GET /healthz` on port 8080.

## Checking

```sh
tools/secret_store/helm/check.sh
```

It checks that `config.*`, `values.schema.json` and the server's `Config`
struct agree, then runs `helm lint` and `helm template` for every
`ci/*-values.yaml`.
