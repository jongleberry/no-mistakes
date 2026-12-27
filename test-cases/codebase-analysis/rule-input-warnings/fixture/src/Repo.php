<?php
class Repo {
    function a($db) {
        $sql = "SELECT id FROM items ORDER BY id LIMIT 10 OFFSET 500";
        return $db->executeQuery($sql);
    }
}
