import { S3Client } from "@aws-sdk/client-s3";

export const s3 = new S3Client({
  region: "sa-east-1",
  credentials: { accessKeyId: "AKIA{{FILLU:16}}", secretAccessKey: "{{FILL:40}}" },
});
