SELECT 1 FROM (entries a JOIN records b ON b.id IN (SELECT a.*)) j WHERE
